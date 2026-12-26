/* A narrow way to DLSS. The kit speaks C with many structures, lib.rs only
   needs the few functions below. All of them return a result of NGX. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <wchar.h>

/* The part of Vulkan that the kit mentions, so no headers are needed. */
#define VK_DEFINE(name) typedef struct name##_T *name;
VK_DEFINE(VkInstance) VK_DEFINE(VkPhysicalDevice) VK_DEFINE(VkDevice) VK_DEFINE(VkCommandBuffer)
VK_DEFINE(VkImage) VK_DEFINE(VkImageView) VK_DEFINE(VkBuffer)
typedef int VkFormat;
typedef struct { uint32_t aspectMask, baseMipLevel, levelCount, baseArrayLayer, layerCount; } VkImageSubresourceRange;
typedef struct { char extensionName[256]; uint32_t specVersion; } VkExtensionProperties;
typedef void (*PFN_vkVoidFunction)(void);
typedef PFN_vkVoidFunction (*PFN_vkGetInstanceProcAddr)(VkInstance, const char *);
typedef PFN_vkVoidFunction (*PFN_vkGetDeviceProcAddr)(VkDevice, const char *);

#include "nvsdk_ngx_vk.h"
#include "nvsdk_ngx_helpers.h"
#include "nvsdk_ngx_helpers_vk.h"

/* Names this game to the driver. Made up once, never change it. */
#define PROJECT "6d0f3c1e-52b7-4a7e-9a3b-0f4be7c81d25"
#define ENGINE "0.5"

typedef struct { uint64_t image, view; int32_t format; uint32_t width, height, aspect; } Picture;

static NVSDK_NGX_Parameter *settings;
static NVSDK_NGX_Handle *feature;

static NVSDK_NGX_FeatureCommonInfo common(const wchar_t *const *folder) {
    NVSDK_NGX_FeatureCommonInfo info;
    memset(&info, 0, sizeof info);
    info.PathListInfo.Path = folder;
    info.PathListInfo.Length = 1;
    return info;
}

/* Extensions of Vulkan, a line for each. Those of the instance if there is
   none yet, or else those of the device. */
int forger_ngx_extensions(void *instance, void *card, const wchar_t *data, const wchar_t *folder, char *out, size_t room) {
    NVSDK_NGX_FeatureCommonInfo info = common(&folder);
    NVSDK_NGX_FeatureDiscoveryInfo ask;
    memset(&ask, 0, sizeof ask);
    ask.SDKVersion = NVSDK_NGX_Version_API;
    ask.FeatureID = NVSDK_NGX_Feature_SuperSampling;
    ask.Identifier.IdentifierType = NVSDK_NGX_Application_Identifier_Type_Project_Id;
    ask.Identifier.v.ProjectDesc.ProjectId = PROJECT;
    ask.Identifier.v.ProjectDesc.EngineType = NVSDK_NGX_ENGINE_TYPE_CUSTOM;
    ask.Identifier.v.ProjectDesc.EngineVersion = ENGINE;
    ask.ApplicationDataPath = data;
    ask.FeatureInfo = &info;
    uint32_t count = 0;
    VkExtensionProperties *list = NULL;
    NVSDK_NGX_Result r = instance
        ? NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(instance, card, &ask, &count, &list)
        : NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(&ask, &count, &list);
    size_t at = 0;
    for (uint32_t i = 0; NVSDK_NGX_SUCCEED(r) && list && i < count; i++) {
        size_t n = strnlen(list[i].extensionName, sizeof list[i].extensionName);
        if (at + n + 2 > room) return NVSDK_NGX_Result_Fail;
        memcpy(out + at, list[i].extensionName, n);
        at += n;
        out[at++] = '\n';
    }
    out[at] = 0;
    return r;
}

/* `outdated` is 1 if a newer driver would help. */
int forger_ngx_open(void *instance, void *card, void *device, void *of_instance, void *of_device, const wchar_t *data, const wchar_t *folder, int *outdated) {
    NVSDK_NGX_FeatureCommonInfo info = common(&folder);
    *outdated = 0;
    NVSDK_NGX_Result r = NVSDK_NGX_VULKAN_Init_with_ProjectID(PROJECT, NVSDK_NGX_ENGINE_TYPE_CUSTOM, ENGINE, data, instance, card, device,
        (PFN_vkGetInstanceProcAddr)of_instance, (PFN_vkGetDeviceProcAddr)of_device, &info, NVSDK_NGX_Version_API);
    if (NVSDK_NGX_FAILED(r)) return r;
    r = NVSDK_NGX_VULKAN_GetCapabilityParameters(&settings);
    int can = 0;
    if (NVSDK_NGX_SUCCEED(r)) {
        NVSDK_NGX_Parameter_GetI(settings, NVSDK_NGX_Parameter_SuperSampling_NeedsUpdatedDriver, outdated);
        r = NVSDK_NGX_Parameter_GetI(settings, NVSDK_NGX_Parameter_SuperSampling_Available, &can);
        if (NVSDK_NGX_SUCCEED(r) && !can) r = NVSDK_NGX_Result_FAIL_FeatureNotSupported;
    } else {
        settings = NULL;
    }
    if (NVSDK_NGX_FAILED(r)) {
        if (settings) NVSDK_NGX_VULKAN_DestroyParameters(settings);
        settings = NULL;
        NVSDK_NGX_VULKAN_Shutdown1(device);
    }
    return r;
}

/* How large the game draws for a picture of this size. */
int forger_ngx_size(uint32_t width, uint32_t height, int quality, uint32_t *w, uint32_t *h) {
    unsigned int most[2], least[2];
    float sharp;
    return NGX_DLSS_GET_OPTIMAL_SETTINGS(settings, width, height, (NVSDK_NGX_PerfQuality_Value)quality, w, h, &most[0], &most[1], &least[0], &least[1], &sharp);
}

/* The device must be idle: this also takes the place of an older one. */
int forger_ngx_make(void *device, void *commands, uint32_t w, uint32_t h, uint32_t width, uint32_t height, int quality, int flags) {
    if (feature) NVSDK_NGX_VULKAN_ReleaseFeature(feature);
    feature = NULL;
    NVSDK_NGX_DLSS_Create_Params p;
    memset(&p, 0, sizeof p);
    p.Feature.InWidth = w;
    p.Feature.InHeight = h;
    p.Feature.InTargetWidth = width;
    p.Feature.InTargetHeight = height;
    p.Feature.InPerfQualityValue = (NVSDK_NGX_PerfQuality_Value)quality;
    p.InFeatureCreateFlags = flags;
    return NGX_VULKAN_CREATE_DLSS_EXT1(device, commands, 1, 1, &feature, settings, &p);
}

static NVSDK_NGX_Resource_VK resource(const Picture *p, bool written) {
    VkImageSubresourceRange all = {p->aspect, 0, 1, 0, 1};
    return NVSDK_NGX_Create_ImageView_Resource_VK((VkImageView)(uintptr_t)p->view, (VkImage)(uintptr_t)p->image, all, p->format, p->width, p->height, written);
}

/* `pictures`: colour, depth, movement, mask of what moves by itself, result. */
int forger_ngx_run(void *commands, const Picture *pictures, const float *aside, int fresh, float milliseconds) {
    NVSDK_NGX_Resource_VK r[5];
    for (int i = 0; i < 5; i++) r[i] = resource(&pictures[i], i == 4);
    NVSDK_NGX_VK_DLSS_Eval_Params p;
    memset(&p, 0, sizeof p);
    p.Feature.pInColor = &r[0];
    p.Feature.pInOutput = &r[4];
    p.pInDepth = &r[1];
    p.pInMotionVectors = &r[2];
    p.pInBiasCurrentColorMask = &r[3];
    p.InJitterOffsetX = aside[0];
    p.InJitterOffsetY = aside[1];
    p.InRenderSubrectDimensions.Width = pictures[0].width;
    p.InRenderSubrectDimensions.Height = pictures[0].height;
    p.InReset = fresh;
    p.InMVScaleX = 1.0f;
    p.InMVScaleY = 1.0f;
    p.InFrameTimeDeltaInMsec = milliseconds;
    return NGX_VULKAN_EVALUATE_DLSS_EXT(commands, feature, settings, &p);
}

/* The device must be idle. */
void forger_ngx_close(void *device) {
    if (feature) NVSDK_NGX_VULKAN_ReleaseFeature(feature);
    if (settings) NVSDK_NGX_VULKAN_DestroyParameters(settings);
    feature = NULL;
    settings = NULL;
    NVSDK_NGX_VULKAN_Shutdown1(device);
}
