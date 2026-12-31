#include <metal_stdlib>
using namespace metal;

struct Corner {
    float4 position [[position]];
    float2 uv;
};

vertex Corner fullscreen(uint id [[vertex_id]]) {
    float2 uv = float2((id << 1) & 2, id & 2);
    return { float4(uv.x * 2 - 1, 1 - uv.y * 2, 0, 1), uv };
}

fragment float4 canvas(Corner point [[stage_in]], texture2d<float> image [[texture(0)]]) {
    constexpr sampler linearEdge(coord::normalized, address::clamp_to_edge, filter::linear);
    return float4(image.sample(linearEdge, point.uv).rgb, 1);
}
