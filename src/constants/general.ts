import type {Resolution} from "./types";

export const STANDARD_RESOLUTIONS: Resolution[] = [
    // 16K
    { width: 15360, height: 8640, name: '16K UHD', aliases: ['16K'] },

    // 8K
    { width: 7680, height: 4320, name: '8K UHD', aliases: ['8K', 'FUHD', 'UHD-2', '4320p'] },

    // 5K
    { width: 5120, height: 2880, name: '5K', aliases: ['5K Retina', 'UHD+'] },
    { width: 5120, height: 2160, name: '5K UW', aliases: ['5K Ultrawide'] },

    // Super Ultrawide (32:9)
    { width: 5120, height: 1440, name: 'DQHD', aliases: ['Dual QHD', '32:9 QHD'] },

    // 4K
    { width: 4096, height: 2160, name: 'DCI 4K', aliases: ['Cinema 4K', '4K Cinema'] },
    { width: 3840, height: 2160, name: 'UHD', aliases: ['4K UHD', 'UHD-1', '2160p', '4K'] },
    { width: 3840, height: 1600, name: 'UW4K', aliases: ['WQHD++', 'Ultrawide 4K'] },
    { width: 3840, height: 1080, name: 'DFHD', aliases: ['Dual FHD', '32:9 FHD'] },

    // QHD+ / 1800p
    { width: 3200, height: 1800, name: 'QHD+', aliases: ['WQXGA+', '1800p', '3K'] },

    // Ultrawide QHD (21:9)
    { width: 3440, height: 1440, name: 'UWQHD', aliases: ['UW-QHD', 'Ultrawide QHD'] },

    // QHD / WQHD
    { width: 2560, height: 1600, name: 'WQXGA' },
    { width: 2560, height: 1440, name: 'WQHD', aliases: ['QHD', '1440p', '2K'] },

    // Ultrawide Full HD (21:9)
    { width: 2560, height: 1080, name: 'UWFHD', aliases: ['UW-FHD', 'Ultrawide FHD'] },

    // 2K / Cinema
    { width: 2048, height: 1536, name: 'QXGA' },
    { width: 2048, height: 1152, name: 'QWXGA' },
    { width: 2048, height: 1080, name: 'DCI 2K', aliases: ['Cinema 2K', '2K Cinema'] },

    // Full HD+ (Mobile)
    { width: 2460, height: 1080, name: 'FHD+ 20.5:9' },
    { width: 2400, height: 1080, name: 'FHD+ 20:9' },
    { width: 2340, height: 1080, name: 'FHD+ 19.5:9' },
    { width: 2280, height: 1080, name: 'FHD+ 19:9' },
    { width: 2220, height: 1080, name: 'FHD+ 18.5:9' },
    { width: 2160, height: 1080, name: 'FHD+', aliases: ['Full HD+', '18:9'] },

    // Full HD / 1080p
    { width: 1920, height: 1200, name: 'WUXGA' },
    { width: 1920, height: 1080, name: 'Full HD', aliases: ['FHD', '1080p', '1080i'] },

    // HD+
    { width: 1680, height: 1050, name: 'WSXGA+' },
    { width: 1600, height: 1200, name: 'UXGA' },
    { width: 1600, height: 1024, name: 'WSXGA' },
    { width: 1600, height: 900, name: 'HD+', aliases: ['900p'] },

    // SXGA family
    { width: 1440, height: 900, name: 'WXGA+' },
    { width: 1400, height: 1050, name: 'SXGA+' },
    { width: 1280, height: 1024, name: 'SXGA' },

    // WXGA / HD family
    { width: 1366, height: 768, name: 'WXGA HD', aliases: ['FWXGA', '768p'] },
    { width: 1280, height: 800, name: 'WXGA', aliases: ['WXGA 16:10'] },
    { width: 1280, height: 768, name: 'WXGA 5:3' },
    { width: 1280, height: 720, name: 'HD', aliases: ['720p', '720i'] },

    // XGA family
    { width: 1152, height: 864, name: 'XGA+' },
    { width: 1024, height: 768, name: 'XGA' },
    { width: 1024, height: 600, name: 'WSVGA' },

    // qHD
    { width: 960, height: 640, name: 'DVGA', aliases: ['Double VGA'] },
    { width: 960, height: 540, name: 'qHD', aliases: ['540p', 'Quarter HD'] },

    // SVGA / WVGA
    { width: 854, height: 480, name: 'FWVGA', aliases: ['Full Wide VGA'] },
    { width: 800, height: 600, name: 'SVGA' },
    { width: 800, height: 480, name: 'WVGA' },

    // SD Video (PAL/NTSC)
    { width: 768, height: 576, name: 'PAL+', aliases: ['PAL Square'] },
    { width: 720, height: 576, name: 'PAL', aliases: ['576p', '576i', 'SD PAL'] },
    { width: 720, height: 480, name: 'NTSC', aliases: ['480p', '480i', 'SD NTSC'] },

    // VGA family
    { width: 640, height: 480, name: 'VGA' },
    { width: 640, height: 360, name: 'nHD', aliases: ['360p'] },

    // Quarter/Smaller resolutions
    { width: 480, height: 360, name: 'HVGA+' },
    { width: 480, height: 320, name: 'HVGA', aliases: ['Half VGA'] },
    { width: 400, height: 240, name: 'WQVGA', aliases: ['Wide QVGA'] },
    { width: 320, height: 240, name: 'QVGA', aliases: ['240p', 'Quarter VGA'] },
    { width: 320, height: 200, name: 'CGA' },
    { width: 240, height: 160, name: 'HQVGA' },
    { width: 160, height: 120, name: 'QQVGA' },
];

export const UNIT = {
    GB: 1073741824,
    MB: 1048576,
    kB: 1024,
    B: 0
} as const