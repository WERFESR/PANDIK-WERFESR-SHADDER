//! How the player's settings are shown: which stand together on which page, what they are called, and the ready-made
//! levels of the picture's quality. The menu over the game and the launcher (`schema`) have it from here, so that a
//! level is the same thing in both.
//!
//! It goes by the settings' keys alone and knows nothing of what they do, so that both engines can use it. A key an
//! engine has not is simply not there.

mod words;

/// The words of the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    Turkish,
    English,
}

/// One of two.
pub const fn say(tongue: Tongue, turkish: &'static str, english: &'static str) -> &'static str {
    match tongue {
        Tongue::Turkish => turkish,
        Tongue::English => english,
    }
}

/// Settings that stand together under a heading.
pub struct Group {
    pub turkish: &'static str,
    pub english: &'static str,
    pub keys: &'static [&'static str],
}

/// A page of them.
pub struct Sheet {
    /// Its name in the launcher.
    pub id: &'static str,
    /// Its sign in Windows' icon font.
    pub icon: char,
    pub turkish: &'static str,
    pub english: &'static str,
    pub about_turkish: &'static str,
    pub about_english: &'static str,
    pub groups: &'static [Group],
}

const fn group(turkish: &'static str, english: &'static str, keys: &'static [&'static str]) -> Group {
    Group { turkish, english, keys }
}

pub static SHEETS: [Sheet; 3] = [
    Sheet {
        id: "graphics",
        icon: '\u{E7F4}',
        turkish: "Grafik",
        english: "Graphics",
        about_turkish: "Görüntüyle ilgili bütün ayarlar. Değişen her şey hemen kaydedilir.",
        about_english: "Everything about the picture. Each change is saved at once.",
        groups: &[
            group("Ekran", "Screen", &["resolution", "display_mode", "aspect_ratio", "supersampling", "stretch", "adapter", "frame_rate", "pace", "sync_interval", "gamma", "exposure", "shadow_lift"]),
            group(
                "HDR",
                "HDR",
                &["hdr", "hdr_peak_brightness", "hdr_peak_nits", "hdr_black_level", "hdr_brightness", "hdr_brightness_multiplier", "hdr_paper_white"],
            ),
            group(
                "Büyütme ve kare üretimi",
                "Upscaling and frame generation",
                &[
                    "upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "dlss_preset", "fsr4_int8", "ray_reconstruction", "rr_preset", "beer_rr", "frame_generation",
                    "frame_generator", "reflex", "frame_warp", "frame_warp_reach", "neural_rendering", "neural_rendering_scale", "taa", "scaling_mode",
                ],
            ),
            group(
                "Dokular",
                "Textures",
                &[
                    "texture_detail", "texture_quality", "texture_streaming_quality", "ground_cache", "mip_bias", "vehicle_max_texture_quality", "ped_max_texture_quality", "ped_prop_max_texture_quality",
                    "weapon_max_texture_quality", "decal_quality", "decoration_resolution_shift", "pom_quality",
                ],
            ),
            group(
                "Gölgeler",
                "Shadows",
                &[
                    "directional_shadow_quality", "local_shadow_quality", "shadow_soft_shadows", "shadow_long_shadows", "directional_screen_space_shadow_quality", "world_height_shadow_quality",
                    "shadow_grass_shadows", "shadow_particle_shadows", "shadow_alpha_shadow_quality", "shadow_alpha_tinted_shadows",
                ],
            ),
            group(
                "Işın izleme",
                "Ray tracing",
                &["ray_tracing", "bvh_quality", "rt_directional_shadows", "rt_local_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows", "distant_rt_shadows"],
            ),
            group(
                "Işık ve yansıma",
                "Light and reflections",
                &["global_illumination_quality", "lighting_quality", "reflection_quality", "mirror_quality", "ssro_sample_count", "subsurface_scatter_quality", "alpha_transmission"],
            ),
            group(
                "Hava ve efektler",
                "Air and effects",
                &["volumetrics_quality", "volumetrics_lighting_quality", "volumetrics_raymarch_resolution_unclamped", "timecycle_quality", "particle_quality", "weather", "rain_fix"],
            ),
            group(
                "Su",
                "Water",
                &[
                    "water_quality", "water_lighting_quality", "water_light", "water_simulation_quality", "water_surface_wave_sim_quality", "water_tessellation_quality", "water_reflection_ssr",
                    "water_reflection_res_x", "water_reflection_res_y",
                ],
            ),
            group(
                "Dünya ayrıntısı",
                "Detail of the world",
                &[
                    "draw_scale", "lod_scale", "grass_lod", "tree_quality", "tree_tessellation_enabled", "tessellation", "imposter_quality", "deepsurface_quality", "small_cull_threshold",
                    "vehicle_hd_count", "vehicle_lod_bias", "damage_models_enabled",
                ],
            ),
            group("Karakterler", "Characters", &["hair_simulation_quality", "hair_gpu_memory_budget", "fur_display_quality"]),
            group(
                "Kamera efektleri",
                "Camera effects",
                &[
                    "motion_blur", "motion_blur_scale", "motion_blur_limit", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "darkening_strength", "screen_overlay", "heat_haze",
                    "lens_flare", "lens_flares_screen_res_div_exponent",
                ],
            ),
        ],
    },
    Sheet {
        id: "game",
        icon: '\u{E890}',
        turkish: "Oyun",
        english: "Game",
        about_turkish: "Kamera, kalabalık, dil ve ekrandaki paneller.",
        about_english: "Camera, crowds, language and what is shown over the game.",
        groups: &[
            group("Kamera", "Camera", &["first_person", "first_person_fov"]),
            group("Şehir", "City", &["crowd_density", "traffic_density"]),
            group("Dil ve paneller", "Language and panels", &["game_language", "panel_scale", "panel_side", "panel_opacity", "perf_alerts", "hud_placement", "hud_scale"]),
            group("Görüntü bantları", "Bars", &["pause_bars", "cutscene_bars"]),
            group("Açılış ve pencere", "Start and window", &["skip_intro", "skip_start", "dark_title", "keep_awake", "pause_idle", "screenshot_folder", "dsp_gain"]),
        ],
    },
    Sheet {
        id: "advanced",
        icon: '\u{E9E9}',
        turkish: "Gelişmiş",
        english: "Advanced",
        about_turkish: "Oyunun iç ayarları. Ne yaptığını bilmiyorsan oyunun kendi değerinde bırak.",
        about_english: "The game's inner settings. When in doubt leave them at the game's own values.",
        groups: &[
            group(
                "Doku mesafeleri",
                "Texture distances",
                &[
                    "tex_lod_scale_global", "tex_lod_scale_mat_high", "tex_lod_scale_mat_med", "tex_lod_scale_mat_low", "tex_lod_scale_buildings", "tex_lod_scale_objects", "tex_lod_scale_hd",
                    "tex_lod_scale_orphan_hd", "tex_lod_scale_lod", "tex_lod_scale_slod1", "tex_lod_scale_slod2", "tex_lod_scale_slod3", "tex_lod_scale_slod4", "manual_mip_bias",
                    "max_tex_upgrades_per_frame",
                ],
            ),
            group("Ekran kartı", "Graphics card", &["async_compute_enabled", "transfer_queues_enabled", "vrs_enabled", "map_msaa", "nvapi_cvv", "record_side", "preload_workers"]),
            group(
                "Işın izleme kapalıyken",
                "With ray tracing off",
                &["light_estimate", "neutral_probe", "reflection_estimate", "fog_cap", "mirror_light"],
            ),
            group(
                "Etkisi görülmeyenler",
                "Without a known effect",
                &["graphics_quality_preset", "desired_fps", "sharpen_intensity", "leave_out", "hw_rt_host", "hw_rt_positions", "hw_rt_compact"],
            ),
        ],
    },
];

/// The page and the group a setting stands in.
pub fn place(key: &str) -> Option<(usize, usize)> {
    SHEETS.iter().enumerate().find_map(|(s, sheet)| sheet.groups.iter().position(|g| g.keys.contains(&key)).map(|g| (s, g)))
}

/// A setting's name and what it does, in Turkish.
pub fn turkish(key: &str) -> Option<(&'static str, &'static str)> {
    words::SETTINGS.iter().find(|w| w.0 == key).map(|w| (w.1, w.2))
}

/// The same of a control, by its name in `bindings.ini`.
pub fn turkish_control(key: &str) -> Option<(&'static str, &'static str)> {
    words::CONTROLS.iter().find(|w| w.0 == key).map(|w| (w.1, w.2))
}

/// A value as it is shown: the file's own words are English and short.
pub fn value(tongue: Tongue, key: &str, text: &str) -> String {
    let shown = |tr, en| say(tongue, tr, en).to_owned();
    match (key, text) {
        ("resolution", size) => size.replace('x', " × "),
        ("upscaler_mode", "native") => shown("Tam boy", "Native"),
        ("upscaler" | "frame_generator", "dlss") => "DLSS".into(),
        ("upscaler" | "frame_generator", "fsr") => "FSR".into(),
        ("upscaler" | "frame_generator", "xess") => "XeSS".into(),
        ("upscaler", "off") => shown("Oyunun kendi", "The game's own"),
        ("upscaler_sharpener", name) => name.to_uppercase(),
        ("texture_detail", "full") => shown("Tam", "Full"),
        ("screenshot_folder", "pictures") => shown("Resimler", "Pictures"),
        ("screenshot_folder", "captures") => shown("Videolar\\Captures", "Videos\\Captures"),
        ("screenshot_folder", "tequila") => shown("Kayıtların yanı", "Beside the saves"),
        ("weather", "game") => shown("Oyunun kendi", "The game's own"),
        ("leave_out", "run") => shown("Çalışsın", "Run"),
        ("frame_warp_reach", n) if n.parse::<f32>().is_ok() => format!("{n}°"),
        ("first_person_fov", n) if n.parse::<f32>().is_ok() => format!("{n}°"),
        ("hdr_peak_brightness" | "hdr_paper_white" | "hdr_peak_nits", n) if n.parse::<f32>().is_ok() => format!("{n} nit"),
        ("dlss_preset" | "rr_preset", n) if n.len() == 1 => n.to_uppercase(),
        (_, "off") => shown("Kapalı", "Off"),
        (_, "on") => shown("Açık", "On"),
        (_, "low") => shown("Düşük", "Low"),
        (_, "medium") => shown("Orta", "Medium"),
        (_, "high") => shown("Yüksek", "High"),
        (_, "ultra") => "Ultra".into(),
        (_, "ultra quality") => shown("Ultra kalite", "Ultra quality"),
        (_, "quality") => shown("Kalite", "Quality"),
        (_, "balanced") => shown("Dengeli", "Balanced"),
        (_, "performance") => shown("Performans", "Performance"),
        (_, "ultra performance") => shown("Ultra performans", "Ultra performance"),
        (_, "1 level down") => shown("1 kademe düşük", "1 level down"),
        (_, "2 levels down") => shown("2 kademe düşük", "2 levels down"),
        (_, "borderless") => shown("Çerçevesiz", "Borderless"),
        (_, "windowed") => shown("Pencereli", "Windowed"),
        (_, "boost") => "Boost".into(),
        (_, "auto") => shown("Otomatik", "Auto"),
        (_, "auto-soft") => shown("Otomatik, yumuşak", "Auto, soft"),
        (_, "stable") => shown("Dengeli", "Stable"),
        (_, "always") => shown("Her zaman", "Always"),
        (_, "all") => shown("Hepsi", "All"),
        (_, "left") => shown("Sol", "Left"),
        (_, "right") => shown("Sağ", "Right"),
        (_, "centered") => shown("Ortada", "Centred"),
        (_, "screen edges") => shown("Ekran kenarında", "At the edges"),
        (_, "custom") => shown("Kendi ayarları", "Custom"),
        (_, "rain") => shown("Yağmurlu", "Rain"),
        (_, "varied") => shown("Çeşitli", "Varied"),
        (_, "left out") => shown("Atla", "Left out"),
        (_, "no cap") => shown("Sınırsız", "No cap"),
        (_, "hardware") => shown("Donanım", "Hardware"),
        (_, "software") => shown("Yazılım", "Software"),
        (_, "card") => shown("Kartın kendi", "The card's"),
        (_, "title") => shown("Oyun isteyince", "As the game asks"),
        (_, "Display") => shown("Ekranın bildirdiği", "The screen's"),
        (_, "1 min") => shown("1 dakika", "1 minute"),
        (_, "5 min") => shown("5 dakika", "5 minutes"),
        ("game_language", text) if text.starts_with("Turkce with") => shown("Yama varsa Türkçe", "Turkish with the patch"),
        (_, "turkce") => "Türkçe".into(),
        (_, "english") => "English".into(),
        (_, "francais") => "Français".into(),
        (_, "deutsch") => "Deutsch".into(),
        (_, "italiano") => "Italiano".into(),
        (_, "espanol") => "Español".into(),
        (_, "espanol_mx") => "Español (México)".into(),
        (_, "portugues_br") => "Português (Brasil)".into(),
        (_, "portugues_pt") => "Português".into(),
        (_, "polski") => "Polski".into(),
        (_, "russkiy") => "Русский".into(),
        (_, "korean") => "한국어".into(),
        (_, "chinese") => "中文".into(),
        // (Turkish writes 0,5.)
        (_, n) if tongue == Tongue::Turkish && n.contains('.') && n.trim_end_matches(['x', '%', ' ']).parse::<f32>().is_ok() => n.replace('.', ","),
        (_, other) => other.to_owned(),
    }
}

/// What a part of the layer says of itself, in the menu's language. The longer pieces stand before what is in them.
pub fn said(text: String, tongue: Tongue) -> String {
    const KNOWN: &[(&str, &str)] = &[
        // (These are the PC engine's.)
        ("No effect while HDR10 is inactive.", "HDR kapalıyken bir şey değiştirmez."),
        ("Windows HDR was off when the game started. Turn it on, then restart the game.", "Oyun açılırken Windows'ta HDR kapalıydı. HDR'yi aç, sonra oyunu yeniden başlat."),
        ("The display refused HDR10 (running SDR). Restart to try again.", "Ekran HDR'yi kabul etmedi, normal görüntü çalışıyor."),
        (" (paper white ", " (beyaz "),
        ("Frame generation rests while a cutscene plays", "Kare üretimi ara sahnede durur"),
        ("Frame generation is off", "Kare üretimi kapalı"),
        ("No frame generation: it needs DLSS, FSR or XeSS as the upscaler", "Kare üretimi için büyütücü DLSS, FSR ya da XeSS olmalı"),
        ("No frame generation: ", "Kare üretimi yok: "),
        (", the most it does on this card", ", bu kartta en çoğu"),
        ("Frame generation: ", "Kare üretimi: "),
        (" in the place of XeSS (", ", XeSS yerine ("),
        ("Off until the next start: it failed (the log says how).", "Çalışmadı, bir sonraki açılışa kadar kapalı. Nedeni logda."),
        ("On: nothing to turn right now.", "Açık, şu an çevirecek bir şey yok."),
        ("Stands aside for this frame generation.", "Bu kare üretimiyle birlikte çalışmaz."),
        ("Stands aside: DLSS frame generation refused what it needs, until the picture's size changes.", "DLSS kare üretimi izin vermediği için durdu."),
        ("Learns how far the mouse turns the camera.", "Farenin kamerayı ne kadar çevirdiğini öğreniyor."),
        ("Waits for a frame of the game's world.", "Oyun dünyasının ilk karesini bekliyor."),
        ("Stands aside: the interface is drawn into the picture.", "Arayüz görüntünün içine çizildiği için durdu."),
        ("DLSS 5 is off", "DLSS 5 kapalı"),
        ("DLSS 5: no frame yet", "DLSS 5 ilk karesini bekliyor"),
        ("Not active: turn on DLSS and Ray Reconstruction, then restart the game. The log says what was missing.", "Çalışmıyor: DLSS ve Ray Reconstruction'ı aç, sonra oyunu yeniden başlat."),
        ("Counts from the next start of the game.", "Oyunu yeniden başlatınca geçerli."),
        ("Active: Ray Reconstruction gets the raw reflection rays.", "Çalışıyor: Ray Reconstruction ham yansıma ışınlarını alıyor."),
        ("Waiting for Ray Reconstruction: turn it on to use Max Ray Tracing.", "Önce Ray Reconstruction açık olmalı."),
        ("Ready, not used in this picture.", "Hazır, bu görüntüde kullanılmıyor."),
        ("Runs now: the game's own.", "Şu an oyunun kendi büyütücüsü çalışıyor."),
        ("Runs now: ", "Şu an çalışan: "),
        (" Another one counts from the next reset, if this PC has it.", " Seçtiğin, görüntü yenilenince geçer (bu bilgisayarda varsa)."),
        ("Waits for the title's frame reset.", "Görüntü yenilenince geçecek."),
        ("Taken at the next start.", "Yeniden başlatınca geçerli."),
        ("Series S native mode unavailable. Using Quality.", "Series S'te tam boy yok, Kalite kullanılıyor."),
        ("The title's own upscaler is not sharpened.", "Oyunun kendi büyütücüsü keskinleştirilmez."),
        ("FSR's own sharpening (RCAS).", "FSR'ın kendi keskinleştirmesi (RCAS)."),
        ("Off (DLSS Super Resolution active).", "Kapalı, DLSS büyütme çalışıyor."),
        ("On (waiting for G-buffer pass).", "Açık, ilk kareyi bekliyor."),
        ("Fell back to DLSS SR after driver refusals.", "Sürücü kabul etmedi, normal DLSS çalışıyor."),
        ("Unavailable (NGX SuperSamplingDenoising missing; check bin/dlss/nvngx_dlssd.dll).", "Kullanılamıyor: bin\\dlss\\nvngx_dlssd.dll eksik."),
        ("Needs the layer's upscaler (DLSS or FSR) on.", "Önce görüntü büyütücü (DLSS ya da FSR) açık olmalı."),
        ("Intel XeLL has its place with XeSS frame generation.", "XeSS kare üretimiyle bu işi Intel XeLL yapar."),
        ("Paused while XeSS frame generation uses Intel XeLL.", "XeSS kare üretimi çalışırken durur."),
        ("Given to the driver at the title's next frame.", "Bir sonraki karede geçerli."),
        ("The driver refused the mode.", "Sürücü bu kipi kabul etmedi."),
        ("Requested, but Windows HDR is off on this display (running SDR).", "İstendi ama Windows'ta HDR kapalı; normal görüntü çalışıyor."),
        ("now: borderless fullscreen", "Şu an çerçevesiz tam ekran."),
        ("now: windowed", "Şu an pencerede."),
        (" on DLSS's picture (linear HDR).", " DLSS görüntüsünde çalışıyor (HDR)."),
        (" on DLSS's picture (SDR).", " DLSS görüntüsünde çalışıyor."),
        (" on DLSS's picture.", " DLSS görüntüsünde çalışıyor."),
        (" answers.", " çalışıyor."),
        (" not there: ", " yok: "),
        ("Not there: ", "Kullanılamıyor: "),
        ("Active: HDR10", "Açık: HDR10"),
        ("Active (", "Çalışıyor ("),
        ("Paused for GPU memory. Waiting for 300 stable frames.", "Kart belleği dolduğu için durdu, yer açılınca devam eder."),
        ("Paused: openNR conflicts with DLSS FG and MFG Unlocker.", "Durdu: DLSS kare üretimi ve MFG kilidiyle birlikte çalışmaz."),
        ("Enable DLSS, FSR or XeSS upscaling to use Neural Rendering.", "Önce görüntü büyütücü (DLSS, FSR ya da XeSS) açık olmalı."),
        ("Waiting for depth and motion vectors from DLSS, FSR or XeSS.", "Büyütücünün ilk karesini bekliyor."),
        ("Active at ", "Çalışıyor, boyut: "),
        (" Pending ", " Sıradaki: "),
        (" resolution.", "."),
        ("XeSS FG activates on restart — click 'Restart game' below (or pick XeSS in the launcher).", "XeSS kare üretimi yeniden başlatınca açılır."),
        (" generates (chosen at startup)", " kare üretiyor"),
        ("; these entries count in a run without it.", "."),
        (" frame generation is on (chosen at startup)", " kare üretimi açık"),
        (", waiting for the upscaler's frames", ", büyütücünün ilk karesini bekliyor"),
        (" to each frame (", " ek kare ("),
        (": taken at the title's next present.", ": bir sonraki karede geçerli."),
        ("FSR generates ", "FSR kare üretiyor: "),
        ("), by ", "), sürüm "),
        (" Its most is ", " En çok "),
        ("nvngx_latewarp.dll not found (place in dlss/ or streamline/)", "nvngx_latewarp.dll bulunamadı, dlss klasörüne konmalı"),
        ("(calibrating camera...)", "(kamera ölçülüyor)"),
        ("not in effect: the title's band choice is not the layer's on this build", "Oyunun bu sürümünde çalışmıyor"),
        ("Off (DLSS filter: ", "Kapalı ("),
        (" failed: ", " çalışmadı: "),
        ("Crowd density hooks are unavailable for this build.", "Oyunun bu sürümünde çalışmıyor."),
        ("Traffic density hooks are unavailable for this build.", "Oyunun bu sürümünde çalışmıyor."),
        (" upscalings, ", " kare, "),
        (" SR fallbacks)", " kare normal DLSS)"),
    ];
    match tongue {
        Tongue::English => text,
        Tongue::Turkish => KNOWN.iter().fold(text, |text, (english, turkish)| text.replace(english, turkish)),
    }
}

/// A ready-made level of quality.
pub struct Level {
    pub id: &'static str,
    pub turkish: &'static str,
    pub english: &'static str,
    pub about_turkish: &'static str,
    pub about_english: &'static str,
}

pub static LEVELS: [Level; 5] = [
    Level {
        id: "very_low",
        turkish: "Çok düşük",
        english: "Very low",
        about_turkish: "En çok FPS. Gölge, su, yansıma ve uzaktaki ayrıntılar en sade haline iner; dokular iki kademe küçülür.",
        about_english: "The most frames. Shadows, water, reflections and far detail at their plainest; textures two levels smaller.",
    },
    Level {
        id: "low",
        turkish: "Düşük",
        english: "Low",
        about_turkish: "Eski ve 6-8 GB kartlar için. Görüntü sadeleşir ama dünya eksilmez; dokular bir kademe küçülür.",
        about_english: "For older cards and those with 6 to 8 GB. Plainer, but nothing of the world is missing; textures one level smaller.",
    },
    Level {
        id: "medium",
        turkish: "Orta",
        english: "Medium",
        about_turkish: "Görüntü ile hız arasında denge. RTX 3060 düzeyindeki kartlar için iyi bir başlangıç.",
        about_english: "A balance of picture and speed. A good start for cards like an RTX 3060.",
    },
    Level {
        id: "high",
        turkish: "Yüksek",
        english: "High",
        about_turkish: "Gölge, ışık, su ve dokular yüksek. RTX 4070 düzeyi ve üstü için.",
        about_english: "Shadows, light, water and textures at high. For cards like an RTX 4070 and above.",
    },
    Level {
        id: "very_high",
        turkish: "Çok yüksek",
        english: "Very high",
        about_turkish: "Oyunun verebildiği en iyi görüntü. Çok ağırdır; 16 GB belleği olan güçlü kartlar için.",
        about_english: "The best the game has. Very heavy; for strong cards with 16 GB.",
    },
];

/// The values a level sets, key by key: from very low to very high. (`default`: the game's own for the console it plays.) What the player sees
/// as a matter of taste (blur, lens, crowds) and what fits the screen (size, upscaler, frame rate) no level touches. Nor does it touch the
/// lamps' ray-traced shadows, which flicker on some cards above low.
pub static LEVEL_VALUES: &[(&str, [&str; 5])] = &[
    ("texture_detail", ["2 levels down", "1 level down", "full", "full", "full"]),
    ("texture_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("texture_streaming_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("vehicle_max_texture_quality", ["medium", "medium", "high", "high", "ultra"]),
    ("ped_max_texture_quality", ["medium", "medium", "high", "high", "ultra"]),
    ("ped_prop_max_texture_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("weapon_max_texture_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("decal_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("decoration_resolution_shift", ["2", "1", "default", "0", "0"]),
    ("pom_quality", ["low", "low", "medium", "high", "ultra"]),
    ("directional_shadow_quality", ["low", "low", "medium", "high", "ultra"]),
    ("local_shadow_quality", ["low", "low", "medium", "high", "ultra"]),
    ("shadow_soft_shadows", ["low", "low", "medium", "high", "ultra"]),
    ("shadow_long_shadows", ["off", "on", "on", "on", "on"]),
    ("directional_screen_space_shadow_quality", ["0", "1", "1", "2", "3"]),
    ("world_height_shadow_quality", ["0", "1", "1", "2", "3"]),
    ("shadow_grass_shadows", ["low", "low", "low", "medium", "high"]),
    ("shadow_particle_shadows", ["off", "off", "on", "on", "on"]),
    ("shadow_alpha_shadow_quality", ["low", "low", "medium", "high", "ultra"]),
    ("bvh_quality", ["low", "low", "medium", "high", "ultra"]),
    ("rt_directional_shadows", ["medium", "medium", "medium", "high", "ultra"]),
    ("rt_lod_light_shadows", ["off", "off", "on", "on", "on"]),
    ("rt_dynamic_shadows", ["off", "on", "on", "on", "on"]),
    ("global_illumination_quality", ["low", "low", "medium", "high", "ultra"]),
    ("lighting_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("reflection_quality", ["low", "low", "medium", "high", "ultra"]),
    ("mirror_quality", ["low", "low", "medium", "medium", "high"]),
    ("ssro_sample_count", ["1", "1", "2", "2", "4"]),
    ("subsurface_scatter_quality", ["low", "low", "medium", "high", "ultra"]),
    ("alpha_transmission", ["low", "low", "medium", "high", "ultra"]),
    ("volumetrics_quality", ["low", "low", "medium", "high", "ultra"]),
    ("volumetrics_lighting_quality", ["low", "low", "low", "medium", "high"]),
    ("volumetrics_raymarch_resolution_unclamped", ["off", "off", "off", "off", "on"]),
    ("timecycle_quality", ["low", "medium", "medium", "high", "ultra"]),
    ("particle_quality", ["low", "low", "medium", "high", "ultra"]),
    ("water_quality", ["low", "low", "medium", "high", "ultra"]),
    ("water_lighting_quality", ["low", "low", "medium", "high", "ultra"]),
    ("water_simulation_quality", ["low", "low", "medium", "high", "ultra"]),
    ("water_surface_wave_sim_quality", ["low", "low", "medium", "high", "ultra"]),
    ("water_tessellation_quality", ["low", "low", "low", "medium", "high"]),
    ("water_reflection_ssr", ["off", "on", "on", "on", "on"]),
    ("water_reflection_res_x", ["256", "512", "512", "1024", "2048"]),
    ("water_reflection_res_y", ["128", "256", "256", "512", "1024"]),
    ("lod_scale", ["0.5", "0.75", "default", "1.25", "1.5"]),
    ("grass_lod", ["0.5", "0.75", "default", "1", "1.5"]),
    ("tree_quality", ["low", "low", "medium", "high", "ultra"]),
    ("tree_tessellation_enabled", ["off", "off", "off", "on", "on"]),
    ("tessellation", ["low", "low", "medium", "high", "ultra"]),
    ("imposter_quality", ["low", "low", "medium", "high", "ultra"]),
    ("deepsurface_quality", ["low", "medium", "high", "high", "ultra"]),
    ("small_cull_threshold", ["2", "1", "1", "1", "0.5"]),
    ("vehicle_hd_count", ["1", "2", "default", "default", "8"]),
    ("vehicle_lod_bias", ["0.5", "default", "default", "default", "-0.5"]),
    ("hair_simulation_quality", ["low", "low", "medium", "high", "ultra"]),
    ("hair_gpu_memory_budget", ["low", "low", "low", "medium", "high"]),
    ("fur_display_quality", ["low", "low", "medium", "high", "ultra"]),
];

/// So much memory (GB) a card should have for a level; `None`: whatever the game itself runs on does.
pub fn level_needs(level: usize) -> Option<u32> {
    [None, None, None, Some(10), Some(16)].get(level).copied().flatten()
}

/// The level whose values these are. `now`: the file's value of a key, `None` where the engine has it not.
pub fn level(mut now: impl FnMut(&str) -> Option<String>) -> Option<usize> {
    let mut left = [true; 5];
    for (key, values) in LEVEL_VALUES {
        if let Some(is) = now(key) {
            for (left, value) in left.iter_mut().zip(values) {
                *left &= is == *value;
            }
        }
    }
    left.iter().position(|&l| l)
}

fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list<T>(of: impl IntoIterator<Item = T>, each: impl FnMut(T) -> String) -> String {
    format!("[{}]", of.into_iter().map(each).collect::<Vec<_>>().join(","))
}

/// For the launcher: the pages with their groups, and the levels with their values.
pub fn sheets_and_levels() -> String {
    let sheets = list(&SHEETS, |s| {
        let groups = list(s.groups, |g| format!("{{\"tr\":{},\"en\":{},\"keys\":{}}}", json(g.turkish), json(g.english), list(g.keys, |k| json(k))));
        format!("{{\"id\":{},\"tr\":{},\"en\":{},\"about_tr\":{},\"groups\":{groups}}}", json(s.id), json(s.turkish), json(s.english), json(s.about_turkish))
    });
    let levels = list(LEVELS.iter().enumerate(), |(i, l)| {
        let values: Vec<String> = LEVEL_VALUES.iter().map(|(k, v)| format!("{}:{}", json(k), json(v[i]))).collect();
        format!("{{\"id\":{},\"tr\":{},\"en\":{},\"about_tr\":{},\"needs_gb\":{},\"values\":{{{}}}}}", json(l.id), json(l.turkish), json(l.english), json(l.about_turkish), level_needs(i).unwrap_or(0), values.join(","))
    });
    format!("\"sheets\":{sheets},\"levels\":{levels}")
}

/// For the launcher: what a setting and its values are called in Turkish.
pub fn words_of<'a>(key: &str, values: impl IntoIterator<Item = &'a str>) -> String {
    let (name, about) = turkish(key).unwrap_or_default();
    format!("\"label_tr\":{},\"about_tr\":{},\"names_tr\":{}", json(name), json(about), list(values, |v| json(&value(Tongue::Turkish, key, v))))
}

/// The language Windows is shown in, or the one `LARP_MENU_LANG` names.
#[cfg(windows)]
pub fn tongue() -> Tongue {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    static SAID: std::sync::OnceLock<Tongue> = std::sync::OnceLock::new();
    *SAID.get_or_init(|| match std::env::var("LARP_MENU_LANG").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "tr" | "turkce" => Tongue::Turkish,
        "en" | "english" => Tongue::English,
        // SAFETY: a plain question. (The low ten bits are the language, 0x1f Turkish.)
        _ if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x1f => Tongue::Turkish,
        _ => Tongue::English,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stands_in_two_places_and_all_have_turkish_names() {
        let keys: Vec<&str> = SHEETS.iter().flat_map(|s| s.groups).flat_map(|g| g.keys).copied().collect();
        for (i, key) in keys.iter().enumerate() {
            assert!(!keys[..i].contains(key), "{key} twice");
            assert!(turkish(key).is_some(), "{key} has no Turkish name");
        }
    }

    #[test]
    fn each_level_is_found_again_and_a_change_makes_it_none() {
        for l in 0..LEVELS.len() {
            let of = |key: &str| LEVEL_VALUES.iter().find(|v| v.0 == key).map(|v| v.1[l].to_owned());
            assert_eq!(level(of), Some(l));
            assert_eq!(level(|key| if key == "tree_quality" { Some("default".into()) } else { of(key) }), None);
        }
        assert!(LEVEL_VALUES.iter().all(|v| place(v.0).is_some_and(|p| p.0 == 0)), "levels are of the graphics page");
    }
}
