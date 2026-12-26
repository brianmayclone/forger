//! Finds a graphics card that can follow rays, and its memory.

use std::ffi::{c_void, CStr, CString};

use ash::{khr, vk};

pub type Outcome<T> = Result<T, String>;

pub fn why(what: &'static str) -> impl Fn(vk::Result) -> String {
    move |e| format!("{what}: {e}")
}

#[cfg(windows)]
use khr::external_memory_win32 as export;
#[cfg(windows)]
const EXPORT: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_WIN32;
#[cfg(not(windows))]
use khr::external_memory_fd as export;
#[cfg(not(windows))]
const EXPORT: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD;

/// What a buffer for OpenGL is used for.
const SHARED: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(vk::BufferUsageFlags::STORAGE_BUFFER.as_raw() | vk::BufferUsageFlags::TRANSFER_SRC.as_raw() | vk::BufferUsageFlags::TRANSFER_DST.as_raw());

pub struct Device {
    _entry: ash::Entry,
    instance: ash::Instance,
    pub vk: ash::Device,
    pub accel: khr::acceleration_structure::Device,
    pub queue: vk::Queue,
    memory: vk::PhysicalDeviceMemoryProperties,
    pub family: u32,
    pub scratch_step: u64,
    pub name: String,
    /// Tells whether OpenGL draws with the same card.
    pub uuid: [u8; 16],
    export: Option<export::Device>,
    /// Makes large pictures out of small ones, or why nothing does.
    pub dlss: Result<forger_dlss::Dlss, String>,
}

/// All names, if the driver has every one of them.
fn known(names: Vec<CString>, has: &[vk::ExtensionProperties]) -> Outcome<Vec<CString>> {
    match names.iter().find(|n| !has.iter().any(|h| h.extension_name_as_c_str() == Ok(n.as_c_str()))) {
        Some(n) => Err(format!("DLSS needs {}", n.to_string_lossy())),
        None => Ok(names),
    }
}

const NEEDED: [&CStr; 3] = [khr::acceleration_structure::NAME, khr::ray_query::NAME, khr::deferred_host_operations::NAME];

impl Device {
    /// `any` also takes processors that pretend to be a card, for tests.
    pub fn open(any: bool) -> Outcome<Self> {
        // SAFETY: the calls follow the rules of Vulkan, everything they get
        // lives until they return. The same goes for this whole file.
        unsafe {
            let entry = ash::Entry::load().map_err(|_| "Vulkan is not installed")?;
            let app = vk::ApplicationInfo::default().application_name(c"Forger").api_version(vk::API_VERSION_1_2);
            // DLSS asks for more, but the rays do not wait for it.
            let offered = entry.enumerate_instance_extension_properties(None).unwrap_or_default();
            let mut more = forger_dlss::instance_extensions().and_then(|names| known(names, &offered));
            let names: Vec<_> = more.iter().flatten().map(|n| n.as_ptr()).collect();
            let info = vk::InstanceCreateInfo::default().application_info(&app);
            let instance = match entry.create_instance(&info.enabled_extension_names(&names), None) {
                Err(e) if !names.is_empty() => {
                    more = Err(why("DLSS")(e));
                    entry.create_instance(&info, None)
                }
                made => made,
            };
            let instance = instance.map_err(why("Vulkan"))?;
            match Self::pick(&instance, any) {
                Ok((card, family, name)) => {
                    let more = more.and_then(|_| forger_dlss::device_extensions(instance.handle(), card));
                    Self::start(entry, instance, card, family, name, more)
                }
                Err(e) => {
                    instance.destroy_instance(None);
                    Err(e)
                }
            }
        }
    }

    unsafe fn pick(instance: &ash::Instance, any: bool) -> Outcome<(vk::PhysicalDevice, u32, String)> {
        let mut best: Option<(u8, vk::PhysicalDevice, u32, String)> = None;
        for card in instance.enumerate_physical_devices().map_err(why("no graphics card"))? {
            let about = instance.get_physical_device_properties(card);
            let points = match about.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                _ if any => 1,
                _ => continue,
            };
            let has = instance.enumerate_device_extension_properties(card).unwrap_or_default();
            let all = NEEDED.iter().all(|n| has.iter().any(|h| h.extension_name_as_c_str() == Ok(*n)));
            if about.api_version < vk::API_VERSION_1_2 || !all {
                continue;
            }
            let works = vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
            let families = instance.get_physical_device_queue_family_properties(card);
            // Every queue that computes can also copy, not all say so.
            let family = families.iter().position(|f| f.queue_flags.contains(works)).or_else(|| families.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE)));
            let Some(family) = family else { continue };
            // The driver of the maker goes before Dozen, which shows the same
            // card once more by way of Direct3D and may call it a better kind.
            let mut driver = vk::PhysicalDeviceDriverProperties::default();
            instance.get_physical_device_properties2(card, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut driver));
            let points = if driver.driver_id == vk::DriverId::MESA_DOZEN { 0 } else { points };
            if best.as_ref().is_none_or(|(p, ..)| points > *p) {
                let name = about.device_name_as_c_str().unwrap_or(c"?").to_string_lossy().into_owned();
                best = Some((points, card, family as u32, name));
            }
        }
        best.map(|(_, card, family, name)| (card, family, name)).ok_or("no graphics card that follows rays".into())
    }

    unsafe fn start(entry: ash::Entry, instance: ash::Instance, card: vk::PhysicalDevice, family: u32, name: String, more: Outcome<Vec<CString>>) -> Outcome<Self> {
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let has = instance.enumerate_device_extension_properties(card).unwrap_or_default();
        let mut names = NEEDED.map(CStr::as_ptr).to_vec();
        let shares = has.iter().any(|h| h.extension_name_as_c_str() == Ok(export::NAME)) && {
            let asked = vk::PhysicalDeviceExternalBufferInfo::default().usage(SHARED).handle_type(EXPORT);
            let mut told = vk::ExternalBufferProperties::default();
            instance.get_physical_device_external_buffer_properties(card, &asked, &mut told);
            let can = told.external_memory_properties.external_memory_features;
            can.contains(vk::ExternalMemoryFeatureFlags::EXPORTABLE) && !can.contains(vk::ExternalMemoryFeatureFlags::DEDICATED_ONLY)
        };
        if shares {
            names.push(export::NAME.as_ptr());
        }
        let mut more = more.and_then(|names| known(names, &has));
        let plain = names.len();
        for name in more.iter().flatten() {
            // The older kind of what Vulkan 1.2 has itself, both are too many.
            if name.as_c_str() != ash::ext::buffer_device_address::NAME && !names[..plain].iter().any(|n| CStr::from_ptr(*n) == name.as_c_str()) {
                names.push(name.as_ptr());
            }
        }
        let mut core = vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true);
        let mut accel = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default().acceleration_structure(true);
        let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let wanted = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .push_next(&mut core)
            .push_next(&mut accel)
            .push_next(&mut query);
        let made = match instance.create_device(card, &wanted.enabled_extension_names(&names), None) {
            Err(e) if names.len() > plain => {
                more = Err(why("DLSS")(e));
                instance.create_device(card, &wanted.enabled_extension_names(&names[..plain]), None)
            }
            made => made,
        };
        let vk = match made {
            Ok(vk) => vk,
            Err(e) => {
                instance.destroy_instance(None);
                return Err(why("the card does not start")(e));
            }
        };
        let mut limits = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut ids = vk::PhysicalDeviceIDProperties::default();
        instance.get_physical_device_properties2(card, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut limits).push_next(&mut ids));
        let dlss = more.and_then(|_| forger_dlss::Dlss::open(&entry, &instance, card, &vk));
        Ok(Self {
            dlss,
            accel: khr::acceleration_structure::Device::new(&instance, &vk),
            queue: vk.get_device_queue(family, 0),
            memory: instance.get_physical_device_memory_properties(card),
            family,
            scratch_step: limits.min_acceleration_structure_scratch_offset_alignment.max(1) as u64,
            name,
            uuid: ids.device_uuid,
            export: shares.then(|| export::Device::new(&instance, &vk)),
            vk,
            instance,
            _entry: entry,
        })
    }

    fn kind(&self, allowed: u32, wishes: &[vk::MemoryPropertyFlags]) -> Option<u32> {
        let kinds = &self.memory.memory_types[..self.memory.memory_type_count as usize];
        wishes.iter().find_map(|wish| kinds.iter().enumerate().position(|(i, k)| allowed >> i & 1 == 1 && k.property_flags.contains(*wish)).map(|i| i as u32))
    }

    pub fn buffer(&self, size: u64, usage: vk::BufferUsageFlags, place: Place) -> Outcome<Buffer> {
        use vk::MemoryPropertyFlags as M;
        let size = size.max(16);
        let shares = matches!(place, Place::Shared);
        let usage = if shares { SHARED } else { usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS };
        let shared = M::HOST_VISIBLE | M::HOST_COHERENT;
        let wishes: &[M] = match place {
            Place::Card | Place::Shared => &[M::DEVICE_LOCAL, M::empty()],
            Place::Upload => &[shared],
            Place::Read => &[M::from_raw(shared.as_raw() | M::HOST_CACHED.as_raw()), shared],
        };
        let mut outside = vk::ExternalMemoryBufferCreateInfo::default().handle_types(EXPORT);
        let mut info = vk::BufferCreateInfo::default().size(size).usage(usage);
        if shares {
            info = info.push_next(&mut outside);
        }
        // SAFETY: as above.
        unsafe {
            let handle = self.vk.create_buffer(&info, None).map_err(why("buffer"))?;
            let mut made = Buffer { handle, memory: vk::DeviceMemory::null(), address: 0, size, room: 0, bytes: std::ptr::null_mut() };
            let needs = self.vk.get_buffer_memory_requirements(handle);
            // OpenGL of Mesa wants a little more memory than its buffer has.
            made.room = if shares { (needs.size + 1).next_multiple_of(1 << 16) } else { needs.size };
            let filled = (|| {
                let kind = self.kind(needs.memory_type_bits, wishes).ok_or("no fitting memory")?;
                let mut flags = vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
                let wanted = vk::MemoryAllocateInfo::default().allocation_size(made.room).memory_type_index(kind);
                let mut leaves = vk::ExportMemoryAllocateInfo::default().handle_types(EXPORT);
                let wanted = if shares { wanted.push_next(&mut leaves) } else { wanted.push_next(&mut flags) };
                made.memory = self.vk.allocate_memory(&wanted, None).map_err(why("memory"))?;
                self.vk.bind_buffer_memory(handle, made.memory, 0).map_err(why("memory"))?;
                if matches!(place, Place::Upload | Place::Read) {
                    made.bytes = self.vk.map_memory(made.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).map_err(why("memory"))?.cast();
                }
                if shares {
                    return Ok(());
                }
                made.address = self.vk.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(handle));
                Ok::<_, String>(())
            })();
            match filled {
                Ok(()) => Ok(made),
                Err(e) => {
                    self.free(made);
                    Err(e)
                }
            }
        }
    }

    /// A picture on the card, for shaders and for copies.
    pub fn picture(&self, format: vk::Format, [width, height]: [u32; 2], usage: vk::ImageUsageFlags) -> Outcome<Image> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width, height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(usage | vk::ImageUsageFlags::SAMPLED);
        let mut made = Image { memory: vk::DeviceMemory::null(), about: forger_dlss::Picture { format, width, height, aspect: vk::ImageAspectFlags::COLOR, ..Default::default() } };
        // SAFETY: as above.
        let filled = unsafe {
            (|| {
                let image = self.vk.create_image(&info, None).map_err(why("picture"))?;
                made.about.image = image;
                let needs = self.vk.get_image_memory_requirements(image);
                let kind = self.kind(needs.memory_type_bits, &[vk::MemoryPropertyFlags::DEVICE_LOCAL, vk::MemoryPropertyFlags::empty()]).ok_or("no fitting memory")?;
                made.memory = self.vk.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind), None).map_err(why("memory"))?;
                self.vk.bind_image_memory(image, made.memory, 0).map_err(why("memory"))?;
                let view = vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(Image::ALL);
                made.about.view = self.vk.create_image_view(&view, None).map_err(why("picture"))?;
                Ok::<_, String>(())
            })()
        };
        match filled {
            Ok(()) => Ok(made),
            Err(e) => {
                self.free_picture(made);
                Err(e)
            }
        }
    }

    /// Nothing on the card may still use it.
    pub fn free_picture(&self, image: Image) {
        // SAFETY: the caller has waited for the card.
        unsafe {
            self.vk.destroy_image_view(image.about.view, None);
            self.vk.destroy_image(image.about.image, None);
            self.vk.free_memory(image.memory, None);
        }
    }

    pub fn shares(&self) -> bool {
        self.export.is_some()
    }

    /// A handle for the memory of a shared buffer. Whoever gets it closes it.
    pub fn handle(&self, buffer: &Buffer) -> Outcome<isize> {
        let export = self.export.as_ref().ok_or("nothing is shared")?;
        // SAFETY: made with `Place::Shared`, so it may leave.
        unsafe {
            #[cfg(windows)]
            let handle = export.get_memory_win32_handle(&vk::MemoryGetWin32HandleInfoKHR::default().memory(buffer.memory).handle_type(EXPORT));
            #[cfg(not(windows))]
            let handle = export.get_memory_fd(&vk::MemoryGetFdInfoKHR::default().memory(buffer.memory).handle_type(EXPORT));
            handle.map(|h| h as isize).map_err(why("sharing"))
        }
    }

    /// Nothing on the card may still use it.
    pub fn free(&self, buffer: Buffer) {
        // SAFETY: the caller has waited for the card.
        unsafe {
            self.vk.destroy_buffer(buffer.handle, None);
            self.vk.free_memory(buffer.memory, None);
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: everything made with it is gone or goes with it.
        unsafe {
            let _ = self.vk.device_wait_idle();
            self.dlss = Err(String::new());
            self.vk.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Place {
    Card,
    /// Written by the processor.
    Upload,
    /// Read by the processor.
    Read,
    /// OpenGL can have it, too.
    Shared,
}

pub struct Buffer {
    pub handle: vk::Buffer,
    memory: vk::DeviceMemory,
    pub address: u64,
    pub size: u64,
    /// Of the memory below it, at least `size`.
    pub room: u64,
    bytes: *mut u8,
}

pub struct Image {
    memory: vk::DeviceMemory,
    pub about: forger_dlss::Picture,
}

impl Image {
    pub const ALL: vk::ImageSubresourceRange = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
}

impl Buffer {
    /// Copies plain numbers to a place that the processor can write.
    pub fn write<T: Copy>(&self, at: u64, data: &[T]) {
        let len = std::mem::size_of_val(data);
        assert!(!self.bytes.is_null() && at + len as u64 <= self.size);
        // SAFETY: mapped, and large enough as just checked.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), self.bytes.add(at as usize), len) };
    }

    pub fn mapped(&self) -> *const c_void {
        self.bytes.cast_const().cast()
    }
}

impl Buffer {
    pub fn none() -> Self {
        Self { handle: vk::Buffer::null(), memory: vk::DeviceMemory::null(), address: 0, size: 0, room: 0, bytes: std::ptr::null_mut() }
    }
}
