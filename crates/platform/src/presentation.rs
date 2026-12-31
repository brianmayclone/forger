//! Present the composited game and UI through a Metal layer owned by the window.
use objc2::{
    rc::{autoreleasepool, Retained},
    runtime::ProtocolObject,
};
use objc2_app_kit::{NSColorSpace, NSView};
use objc2_foundation::{NSSize, NSString};
use objc2_metal::*;
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use raw_window_handle::RawWindowHandle;
use std::ptr::NonNull;

// The bindings omit the two selectors that take a CGColorSpaceRef.
// Only pass this opaque pointer from NSColorSpace to CAMetalLayer.
#[repr(C)]
struct ColorSpace([u8; 0]);
unsafe impl objc2::encode::RefEncode for ColorSpace {
    const ENCODING_REF: objc2::encode::Encoding =
        objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGColorSpace", &[]));
}

type Owned<T> = Retained<ProtocolObject<T>>;
const FORMAT: MTLPixelFormat = MTLPixelFormat::BGRA8Unorm;

pub struct Screen {
    layer: Retained<CAMetalLayer>,
    device: Owned<dyn MTLDevice>,
    queue: Owned<dyn MTLCommandQueue>,
    pipeline: Owned<dyn MTLRenderPipelineState>,
    frames: [Frame; 3],
    waiting: bool,
}

#[derive(Default)]
struct Frame {
    texture: Option<Owned<dyn MTLTexture>>,
    pending: Option<Owned<dyn MTLCommandBuffer>>,
}

impl Screen {
    /// Called from winit's main thread with the live window's handle.
    pub unsafe fn open(handle: RawWindowHandle) -> Result<Self, String> {
        let RawWindowHandle::AppKit(raw) = handle else {
            return Err("missing AppKit view".into());
        };
        let view = &*raw.ns_view.as_ptr().cast::<NSView>();
        let device = Retained::from_raw(MTLCreateSystemDefaultDevice()).ok_or("no Metal device")?;
        let queue = device.newCommandQueue().ok_or("no Metal queue")?;
        let library = device
            .newLibraryWithSource_options_error(
                &NSString::from_str(include_str!("picture.metal")),
                None,
            )
            .map_err(|e| e.to_string())?;
        let desc = MTLRenderPipelineDescriptor::new();
        let vertex = library
            .newFunctionWithName(&NSString::from_str("fullscreen"))
            .ok_or("missing vertex shader")?;
        let fragment = library
            .newFunctionWithName(&NSString::from_str("canvas"))
            .ok_or("missing fragment shader")?;
        desc.setVertexFunction(Some(&vertex));
        desc.setFragmentFunction(Some(&fragment));
        desc.colorAttachments()
            .objectAtIndexedSubscript(0)
            .setPixelFormat(FORMAT);
        let pipeline = device
            .newRenderPipelineStateWithDescriptor_error(&desc)
            .map_err(|e| e.to_string())?;
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&device));
        layer.setPixelFormat(FORMAT);
        // The canvas already contains encoded sRGB bytes. Tell the compositor
        // their colour space without adding a transfer function in the shader.
        let srgb = NSColorSpace::sRGBColorSpace();
        let space: *const ColorSpace = objc2::msg_send![&*srgb, CGColorSpace];
        if !space.is_null() {
            let _: () = objc2::msg_send![&*layer, setColorspace: space];
        }
        // Package tests read back the actual drawable, including Retina scaling.
        layer.setFramebufferOnly(false);
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        crate::say!("Metal presentation: {}", device.name());
        Ok(Self {
            layer,
            device,
            queue,
            pipeline,
            frames: Default::default(),
            waiting: false,
        })
    }

    pub fn show(
        &mut self,
        pixels: &[u32],
        size: (u32, u32),
        window: (u32, u32),
        shot: Option<&mut Vec<u32>>,
    ) -> Result<(), &'static str> {
        let (w, h) = (size.0 as usize, size.1 as usize);
        if w.checked_mul(h) != Some(pixels.len()) || pixels.is_empty() {
            return Err("invalid canvas");
        }
        // SAFETY: all encoders use the same device, the input covers exactly
        // w*h BGRA pixels, and a frame's texture is reused only after completion.
        autoreleasepool(|_| unsafe {
            let output = NSSize::new(window.0 as f64, window.1 as f64);
            if self.layer.drawableSize() != output {
                self.layer.setDrawableSize(output);
            }
            let Some(drawable) = self.layer.nextDrawable() else {
                if !self.waiting {
                    crate::say!("Metal waiting for a drawable");
                    self.waiting = true;
                }
                return Ok(());
            };
            if self.waiting {
                crate::say!("Metal drawable available again");
                self.waiting = false;
            }
            let target = drawable.texture();
            self.frames.rotate_left(1);
            let frame = &mut self.frames[0];
            if let Some(previous) = frame.pending.take() {
                previous.waitUntilCompleted();
                if previous.status() == MTLCommandBufferStatus::Error {
                    return Err("render command failed");
                }
            }
            if !frame
                .texture
                .as_ref()
                .is_some_and(|t| (t.width(), t.height()) == (w, h))
            {
                let desc =
                    MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                        FORMAT, w, h, false,
                    );
                // replaceRegion requires CPU-visible storage.
                desc.setStorageMode(if self.device.hasUnifiedMemory() {
                    MTLStorageMode::Shared
                } else {
                    MTLStorageMode::Managed
                });
                desc.setUsage(MTLTextureUsage::ShaderRead);
                frame.texture = self.device.newTextureWithDescriptor(&desc);
            }
            let source = frame.texture.as_ref().ok_or("canvas allocation failed")?;
            let origin = MTLOrigin { x: 0, y: 0, z: 0 };
            let region = MTLRegion {
                origin,
                size: MTLSize {
                    width: w,
                    height: h,
                    depth: 1,
                },
            };
            source.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::from(&pixels[0]).cast(),
                w * 4,
            );
            let pass = MTLRenderPassDescriptor::new();
            let color = pass.colorAttachments().objectAtIndexedSubscript(0);
            color.setTexture(Some(&target));
            color.setLoadAction(MTLLoadAction::DontCare);
            color.setStoreAction(MTLStoreAction::Store);
            let command = self.queue.commandBuffer().ok_or("no command buffer")?;
            let encoder = command
                .renderCommandEncoderWithDescriptor(&pass)
                .ok_or("no render encoder")?;
            encoder.setRenderPipelineState(&self.pipeline);
            encoder.setFragmentTexture_atIndex(Some(source), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
            encoder.endEncoding();
            let (width, height) = (target.width(), target.height());
            let stride = (width * 4).next_multiple_of(256);
            let capture = if shot.is_some() {
                let buf = self
                    .device
                    .newBufferWithLength_options(
                        stride * height,
                        MTLResourceOptions::MTLResourceStorageModeShared,
                    )
                    .ok_or("no capture buffer")?;
                let blit = command.blitCommandEncoder().ok_or("no blit encoder")?;
                blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
                    &target, 0, 0, origin, MTLSize { width, height, depth: 1 },
                    &buf, 0, stride, stride * height,
                );
                blit.endEncoding();
                Some(buf)
            } else {
                None
            };
            command.presentDrawable(ProtocolObject::from_ref(&*drawable));
            command.commit();
            if let (Some(buf), Some(out)) = (capture, shot) {
                command.waitUntilCompleted();
                if command.status() != MTLCommandBufferStatus::Completed {
                    return Err("capture failed");
                }
                if (width, height) != (window.0 as usize, window.1 as usize) {
                    return Err("window changed during capture");
                }
                out.clear();
                for y in 0..height {
                    let row = buf.contents().as_ptr().cast::<u8>().add(y * stride);
                    out.extend_from_slice(std::slice::from_raw_parts(row.cast::<u32>(), width));
                }
            }
            frame.pending = Some(command);
            Ok(())
        })
    }
}
