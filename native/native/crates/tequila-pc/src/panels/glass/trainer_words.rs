//! What the trainer's menu calls things, in Turkish and in English. (The trainer's own texts are in `locales/`, for Tequila's other menu; most of
//! them are only there in English.)
use larp_game::panel::Tongue;

/// An option of the trainer: its key, its name and what it does, each in Turkish and in English.
pub(super) struct Words {
    pub(super) key: &'static str,
    name: [&'static str; 2],
    about: [&'static str; 2],
}

impl Words {
    pub(super) fn name(&self, t: Tongue) -> &'static str {
        self.name[usize::from(t == Tongue::English)]
    }

    pub(super) fn about(&self, t: Tongue) -> &'static str {
        self.about[usize::from(t == Tongue::English)]
    }
}

const fn w(key: &'static str, turkish: &'static str, english: &'static str, about_turkish: &'static str, about_english: &'static str) -> Words {
    Words { key, name: [turkish, english], about: [about_turkish, about_english] }
}

pub(super) fn of(key: &str) -> Option<&'static Words> {
    WORDS.iter().find(|w| w.key == key)
}

pub(super) static WORDS: &[Words] = &[
    // The player.
    w("invincible", "Ölümsüzlük", "Invincible", "Hiçbir şey canını yakmaz.", "Nothing hurts you."),
    w("heal", "Canı doldur", "Heal", "Canın tamamen dolar.", "Fills your health."),
    w("fast_regen", "Can hızlı dolsun", "Fast healing", "Canın 8 kat hızlı yenilenir.", "Health comes back eight times as fast."),
    w("proofs", "Şunlara karşı koruma", "Proof against", "Seçtiğin şey sana zarar vermez: mermi, ateş, patlama ya da üçü birden.", "What you choose does not hurt you: bullets, fire, explosions or all three."),
    w("no_fall_damage", "Düşünce can gitmesin", "No fall damage", "Yüksekten düşmek canını yakmaz.", "Falls do not hurt you."),
    w("never_drown", "Boğulma yok", "Never drown", "Su altında istediğin kadar kalırsın.", "Stay under water as long as you like."),
    w("infinite_stamina", "Sınırsız dayanıklılık", "Endless stamina", "Koşarken ve yüzerken yorulmazsın.", "Run and swim without tiring."),
    w("infinite_focus", "Sınırsız odak", "Endless focus", "Odak çubuğu hep dolu kalır.", "The focus meter stays full."),
    w("ragdoll", "Yere düşme", "Never fall over", "Vurulunca ya da çarpınca düşmez ve sendelemezsin.", "You do not fall or stagger when hit or bumped."),
    w("super_strength", "Süper güç", "Super strength", "Yumruğun karşındakini savurur.", "Your punches throw people."),
    w("noclip", "Uçma modu", "Fly mode", "Duvarlardan geçerek uç: W A S D ile git, Space yukarı, Ctrl aşağı, Shift hızlı. Kapatınca karakterin kameranın olduğu yere iner. Menüyü kapatınca kullanılır.", "Fly through walls: W A S D, Space up, Ctrl down, Shift faster. Turned off, you land where the camera is. Close the menu to use it."),
    w("visibility", "Görünürlük", "Visibility", "Karakterin yarı saydam görünür ya da hiç görünmez.", "Your character is half see-through, or not seen at all."),
    w("all_off", "Bütün hileleri kapat", "All switches off", "Açık olan her şeyi birden kapatır ve öyle kaydeder. Atadığın tuşlar kalır.", "Turns everything off at once and keeps it so. Your keys stay."),
    // Weapons.
    w("infinite_ammo", "Sınırsız mermi", "Endless ammo", "Silahlarının mermisi hiç bitmez.", "Your weapons never run out."),
    w("damage", "Silah hasarı", "Damage", "Vuruşların 3 kat hasar verir ya da tek vuruşta öldürür.", "Your hits do three times the damage, or kill at once."),
    w("fire_ammo", "Yakan mermi", "Fire ammo", "Mermilerin değdiği yeri tutuşturur.", "Your bullets set things on fire."),
    w("explosive_ammo", "Patlayan mermi", "Explosive ammo", "Mermilerin değdiği yerde patlar.", "Your bullets explode."),
    w("no_weapon_wear", "Silahlar kirlenmesin", "Weapons stay clean", "Silahların is, kir ve pas tutmaz.", "No soot, dirt or rust on your weapons."),
    w("clean_weapon", "Silahı temizle", "Clean the weapon", "Elindeki silahın isi, kiri ve pası gider.", "Takes soot, dirt and rust off the weapon you hold."),
    // The vehicle.
    w("fix_vehicle", "Tamir et ve temizle", "Repair and clean", "İçinde olduğun araç yeni gibi olur.", "The vehicle you are in is as new."),
    w("auto_repair", "Kendi kendine tamir", "Repairs itself", "Araç iki saniyede bir tamir olur.", "The vehicle is repaired every two seconds."),
    w("always_clean", "Hep temiz kalsın", "Always clean", "Araç kirlenmez.", "The vehicle stays clean."),
    w("make_filthy", "Aracı kirlet", "Make it filthy", "Aracı çamura ve toza bular.", "Mud and dirt all over the vehicle."),
    w("refuel", "Depoyu doldur", "Refuel", "Aracın yakıtı tamamen dolar.", "Fills the tank."),
    w("infinite_fuel", "Sınırsız yakıt", "Endless fuel", "Depo hep dolu kalır.", "The tank stays full."),
    w("invincible_vehicle", "Yıkılmaz araç", "Invincible vehicle", "Araç hasar almaz, lastikleri patlamaz.", "The vehicle takes no damage and its tyres do not burst."),
    w("no_dents", "Ezik ve yangın yok", "No dents or fires", "Kaporta ezilmez, farlar kırılmaz, motor ve depo yanmaz.", "No dents, no broken lights, no burning engine or tank."),
    w("tyres_never_burst", "Lastik patlamasın", "Tyres never burst", "Aracın lastikleri patlamaz.", "The tyres cannot be burst."),
    w("seatbelt", "Emniyet kemeri", "Seatbelt", "Kazada ön camdan fırlamazsın.", "You do not fly through the windscreen."),
    w("flip", "Aracı düz çevir", "Put on its wheels", "Ters dönen aracı tekerleklerinin üstüne koyar.", "Turns an upturned vehicle over."),
    w("auto_flip", "Kendi kendine düzelsin", "Rights itself", "Araç birkaç saniye ters ya da yan kalırsa düzelir.", "Left on its roof or side for some seconds, it is put back on its wheels."),
    w("boost", "İleri fırlat", "Boost forward", "Aracı bir anda hızla ileri iter.", "Pushes the vehicle forward fast."),
    w("unlimited_nitrous", "Sınırsız nitro", "Endless nitrous", "Araca nitro takar ve hep dolu tutar.", "Fits nitrous and keeps it full."),
    w("stop_vehicle", "Aracı durdur", "Stop the vehicle", "Araç olduğu yerde durur.", "Stops your vehicle dead."),
    w("freeze_vehicle", "Aracı yerinde tut", "Freeze the vehicle", "Araç havada ya da yerde, tam olduğu yerde kalır.", "The vehicle stays where it is, on the ground or in the air."),
    w("engine", "Motoru aç / kapat", "Engine on / off", "Aracın motorunu kapatır ya da çalıştırır.", "Turns the engine off or on."),
    w("lights", "Farlar", "Lights", "Her basışta sırayla: oyunun kendi, açık, kapalı.", "One after another: the game's own, on, off."),
    w("doors", "Kapıları aç / kapat", "Doors open / shut", "Aracın bütün kapılarını açar ya da kapatır.", "Opens all doors, or shuts them."),
    w("hazards", "Dörtlüler", "Hazard lights", "İki sinyali birden yakar ya da söndürür.", "Both indicators on, or off."),
    w("sirens", "Siren", "Sirens", "Polis, ambulans ve itfaiye araçlarının sirenini açar ya da kapatır.", "An emergency vehicle's sirens on or off."),
    w("lock_vehicle", "Kilitle / kilidi aç", "Lock / unlock", "Aracını kilitler ya da kilidini açar.", "Locks your vehicle, or unlocks it."),
    w("neon", "Neon ışık", "Neon underglow", "Aracın altında, dört yanında neon yanar.", "Neon under the vehicle, on all four sides."),
    w("invisible_vehicle", "Görünmez araç", "Invisible vehicle", "Araç görünmez olur; kapatınca geri gelir.", "The vehicle is not seen until you turn this off."),
    w("radio_next", "Radyoda sonraki şarkı", "Next track", "Çalan kanalda bir sonraki şarkıya geçer.", "Skips to the next track of the station."),
    w("remove_tracker", "Takip cihazını sök", "Remove the tracker", "Polis aracı izleyemez. İlk kullanımda birkaç saniye sürer.", "The police cannot follow the vehicle. The first use takes some seconds."),
    // The police.
    w("clear_wanted", "Aranmayı temizle", "Clear wanted level", "Yıldızlar, suçlar ve polisin ilgisi silinir.", "Clears your stars, crimes and heat."),
    w("wanted", "Yıldız ver", "Raise wanted level", "Bir yıldız ekler ya da en yüksek seviyeye çıkarır.", "One star more, or the highest level."),
    w("never_wanted", "Yıldız hiç gelmesin", "Never wanted", "Ne yaparsan yap polis peşine düşmez.", "The police never come after you."),
    w("police_ignore", "Polis görmezden gelsin", "Police ignore you", "Polis yaptıklarına bakmaz.", "The police overlook what you do."),
    w("everyone_ignores", "Kimse umursamasın", "Everyone ignores you", "İnsanlar da polis de seni fark etmez.", "People and police take no notice of you."),
    w("no_random_police", "Devriye polisi olmasın", "No police on patrol", "Sokakta devriye gezen polis çıkmaz.", "No police on patrol appear."),
    w("suspect", "Şüpheli yıldızı", "Suspect stars", "Bir yıldız ekler ya da siler. Altıdan sonra sıfıra döner.", "One more or one fewer; after six, back to none."),
    w("lock_suspect_stars", "Şüpheli yıldızı sabit kalsın", "Hold suspect stars", "Açtığın andaki sayıda tutar.", "Holds them where they are when you turn this on."),
    // The world.
    w("time_of_day", "Saat", "Time of day", "Oyunun saatini üçer saat arayla seç. Saat oradan işlemeye devam eder.", "Three hours a step; the clock goes on from there."),
    w("sync_clock", "Gerçek saatle aynı olsun", "The PC's own time", "Oyunun saati bilgisayarın saatiyle birlikte ilerler.", "The game's clock follows the PC's, to the second."),
    w("weather", "Hava", "Weather", "Seçtiğin hava hemen gelir. İlk seçenek havayı oyuna geri bırakır.", "The weather you choose comes at once. The first gives the game its own back."),
    w("weather_rain", "Yağmur miktarı", "Rain", "Hava nasıl olursa olsun yağmur bu kadar yağar.", "How hard it rains, whatever the weather."),
    w("wind", "Rüzgar", "Wind", "Rüzgar en az bu kadar eser. En solda havanın kendi rüzgarı.", "The wind blows at least this hard. Far left: the weather's own."),
    w("weather_cycle", "Hava kendiliğinden değişsin", "Weather changes by itself", "Seçtiğin aralıkla rastgele başka bir hava gelir.", "Another weather, picked at random, this often."),
    w("waves", "Deniz dalgası", "Waves", "0 durgun deniz, 12 kasırga.", "From 0, calm, to 12, a hurricane."),
    w("sea_level", "Deniz seviyesi", "Sea level", "Sola çekince deniz 100 metreye kadar çekilir, sağa çekince karaya 2 metreye kadar yükselir.", "Left drains the sea down to 100 m, right floods the land up to 2 m."),
    w("area_clear", "Etraf boş olsun", "Empty streets", "Çevrende insan, trafik ya da ikisi birden olmaz.", "No people around you, no traffic, or neither."),
    w("nuke_waypoint", "İşareti havaya uçur", "Blow up the waypoint", "Haritadaki işarette büyük patlamalar olur. İşaret en az 150 metre uzakta olmalı.", "Big explosions at the map's waypoint, at least 150 m away."),
    w("reveal_map", "Haritayı aç", "Reveal the map", "Haritanın bütün sisi kalkar. İki kez bas: geri alınamaz.", "Clears the fog from the whole map. Press twice: it cannot be undone."),
    // Teleport.
    w("waypoint", "Haritadaki işarete git", "To the waypoint", "Önce haritaya işaret koy. Araçtaysan araçla birlikte gidersin.", "Set a waypoint on the map first. The vehicle you are in comes with you."),
    w("auto_waypoint", "İşaret koyunca kendin git", "Go to each new waypoint", "Haritaya her işaret koyduğunda oraya gidersin.", "Each waypoint you set takes you there."),
    w("objective", "Görev hedefine git", "To the mission's objective", "Görevin GPS yolunun sonuna gidersin.", "To the end of the mission's route."),
    w("nearest_road", "En yakın yola git", "To the nearest road", "300 metre içindeki en yakın yola gidersin.", "Within 300 m."),
    w("nearest_vehicle", "En yakın araca bin", "Into the nearest vehicle", "30 metre içindeki en yakın aracın direksiyonuna geçersin.", "To the driver's seat, within 30 m."),
    w("forward_5", "5 metre ileri", "5 metres ahead", "Kapının ya da duvarın öbür yanına geçmek için.", "To get past a door or a wall."),
    w("go_back", "Geri dön", "Go back", "Son ışınlanmadan önceki yerine dönersin.", "To where the last teleport took you from."),
    w("save_position", "Bu yeri kaydet", "Save this place", "Bulunduğun yeri oyun kapanana kadar aklında tutar.", "Remembers where you are until the game closes."),
    w("load_position", "Kayıtlı yere git", "To the saved place", "Kaydettiğin yere gidersin.", "To the place you saved."),
    // Character and money.
    w("add_cash", "Para ekle", "Add money", "Seçtiğin tutar oynadığın karakterin cüzdanına girer.", "Goes into the wallet of the character you play."),
    w("switch_character", "Jason / Lucia değiştir", "Switch Jason / Lucia", "Yanındaki diğer karaktere geçersin. Araçta, görevde ve ara sahnede olmaz.", "Takes over the other one, next to you. Not in a vehicle, a mission or a cutscene."),
    w("jason_profile", "Jason'ın suç profili", "Jason's criminal profile", "Seç, sonra Enter'a bas. Kaydını değiştirir, önce yedek al.", "Choose, then press Enter. It changes your save: back it up first."),
    w("lucia_profile", "Lucia'nın suç profili", "Lucia's criminal profile", "Seç, sonra Enter'a bas. Kaydını değiştirir, önce yedek al.", "Choose, then press Enter. It changes your save: back it up first."),
    w("wetness", "Islat / kurut", "Wet or dry", "Karakterin tamamını, bir yerini ıslatır ya da kurutur.", "Soaks your character, or a part, or dries it."),
    w("hide_me", "Beni saklasın", "Hide me", "Oyunun ara sahnede sakladığı gibi, kimse seni görmez.", "Nobody sees you, as when the game hides the player."),
    // Camera and story.
    w("fly_camera", "Serbest kamera", "Free camera", "Karakterin yerinde kalır, kamera uçar: W A S D, Space yukarı, Ctrl aşağı, Shift hızlı. Yavaş olan fotoğraf için.", "Your character stays, the camera flies: W A S D, Space up, Ctrl down, Shift faster. Slow is for pictures."),
    w("hide_hud", "Ekran yazılarını gizle", "Hide the HUD", "Harita, can ve yazılar görünmez.", "No map, health or text on the screen."),
    w("night_vision", "Gece görüşü", "Night vision", "Gece görüş gözlüğünün görüntüsü.", "The look of the night-vision goggles."),
    w("screen_look_next", "Görüntü filtresi", "Screen look", "Her basışta sıradaki filtre: siyah beyaz, eski film, canlı renkler ve diğerleri. Sonda filtre kalkar.", "The next look each time: black and white, old film, vivid and more, then none."),
    w("skip_cutscenes", "Ara sahneleri atla", "Skip cutscenes", "Ara sahne başlar başlamaz geçilir.", "Skips every cutscene as it starts."),
    w("auto_skip_fail", "Ölünce kontrol noktasına dön", "Back to the checkpoint", "Görevde ölünce ya da yakalanınca kontrol noktasına kendiliğinden döner.", "After you die or are arrested in a mission."),
];

/// The classes of vehicles and weapons, and the sets of weapons.
pub(super) fn class(key: &str, t: Tongue) -> &'static str {
    let (tr, en) = match key {
        "compacts" => ("Küçük arabalar", "Compacts"),
        "sedans" => ("Sedanlar", "Sedans"),
        "coupes" => ("Kupeler", "Coupes"),
        "suvs" => ("SUV'lar", "SUVs"),
        "pickups" => ("Pikaplar", "Pickups"),
        "muscle" => ("Amerikan kasları", "Muscle cars"),
        "sports" => ("Spor arabalar", "Sports cars"),
        "sports_classics" => ("Klasik sporlar", "Sports classics"),
        "super" => ("Süper arabalar", "Supercars"),
        "off_road" => ("Arazi araçları", "Off-road"),
        "vans" => ("Minibüs ve vanlar", "Vans"),
        "motorcycles" => ("Motosikletler", "Motorcycles"),
        "bicycles" => ("Bisikletler", "Bicycles"),
        "boats" => ("Tekneler", "Boats"),
        "helicopters" => ("Helikopterler", "Helicopters"),
        "planes" => ("Uçaklar", "Planes"),
        "emergency" => ("Polis, ambulans, itfaiye", "Emergency"),
        "military" => ("Askeri araçlar", "Military"),
        "service" => ("Hizmet araçları", "Service"),
        "commercial" => ("Kamyonlar", "Trucks"),
        "industrial" => ("İş makineleri", "Industrial"),
        "utility" => ("Hizmet araçları ve römorklar", "Utility and trailers"),
        "handguns" => ("Tabancalar", "Handguns"),
        "smgs" => ("Hafif makineliler", "SMGs"),
        "shotguns" => ("Pompalılar", "Shotguns"),
        "assault_rifles" => ("Saldırı tüfekleri", "Assault rifles"),
        "tactical_rifles" => ("Taktik tüfekler", "Tactical rifles"),
        "sniper_rifles" => ("Keskin nişancı tüfekleri", "Sniper rifles"),
        "lmgs" => ("Ağır makineliler", "Machine guns"),
        "launchers" => ("Roketatarlar", "Launchers"),
        "throwables" => ("Fırlatılanlar", "Throwables"),
        "melee" => ("Yakın dövüş", "Melee"),
        "tools" => ("Aletler", "Tools"),
        "basic" => ("Temel set", "Basic set"),
        "police" => ("Polis seti", "Police set"),
        "swat" => ("Özel harekat seti", "SWAT set"),
        "heavy" => ("Ağır silah seti", "Heavy set"),
        _ => ("", ""),
    };
    if t == Tongue::Turkish { tr } else { en }
}

/// The picks of the rows that put several options on one, in their order.
pub(super) fn picks(key: &str) -> Option<&'static [(&'static str, &'static str)]> {
    const OFF: (&str, &str) = ("Kapalı", "Off");
    Some(match key {
        "ragdoll" => &[OFF, ("Açık", "On")],
        "proofs" => &[OFF, ("Mermi", "Bullets"), ("Ateş", "Fire"), ("Patlama", "Explosions"), ("Üçü birden", "All three")],
        "visibility" => &[("Normal", "Normal"), ("Yarı saydam", "See-through"), ("Görünmez", "Invisible")],
        "damage" => &[("Normal", "Normal"), ("3 kat", "3 times"), ("Tek vuruş", "One hit")],
        "area_clear" => &[OFF, ("İnsan yok", "No people"), ("Trafik yok", "No traffic"), ("İkisi de yok", "Neither")],
        "fly_camera" => &[OFF, ("Yavaş", "Slow"), ("Hızlı", "Fast")],
        "add_cash" => &[("10.000 $", "$10,000"), ("100.000 $", "$100,000"), ("1.000.000 $", "$1,000,000")],
        "wetness" => &[("Tamamen ıslak", "All wet"), ("Ten", "Skin"), ("Saç", "Hair"), ("Kıyafet", "Clothes"), ("Kurut", "Dry off")],
        "wanted" => &[("+1 yıldız", "+1 star"), ("En yüksek", "The most")],
        "suspect" => &[("+1", "+1"), ("-1", "-1")],
        _ => return None,
    })
}

/// A pick as the trainer names it, in the menu's language.
pub(super) fn pick(name: &str, t: Tongue) -> String {
    const NAMES: &[(&str, &str, &str)] = &[
        ("the game's own", "Oyunun kendi", "The game's own"),
        ("the weather's own", "Havanın kendi", "The weather's own"),
        ("off", "Kapalı", "Off"),
        ("Sunny", "Güneşli", "Sunny"),
        ("Clouds", "Bulutlu", "Clouds"),
        ("Light overcast", "Az kapalı", "Light overcast"),
        ("Overcast", "Kapalı hava", "Overcast"),
        ("Misty", "Puslu", "Misty"),
        ("Fog", "Sisli", "Fog"),
        ("Haze", "Tozlu pus", "Haze"),
        ("Rain", "Yağmurlu", "Rain"),
        ("Heavy rain", "Sağanak", "Heavy rain"),
        ("Thunderstorm", "Fırtına", "Thunderstorm"),
        ("Hurricane", "Kasırga", "Hurricane"),
        ("Sandstorm", "Kum fırtınası", "Sandstorm"),
        ("every minute", "Her dakika", "Every minute"),
        ("Psycho", "Psikopat", "Psycho"),
        ("Violent", "Şiddet yanlısı", "Violent"),
        ("Hardened", "Kaşarlanmış", "Hardened"),
        ("Professional", "Profesyonel", "Professional"),
    ];
    // (With a number before it.)
    const NUMBERED: &[(&str, &str)] = &[
        ("calm", "Durgun"),
        ("light air", "Esinti"),
        ("light breeze", "Hafif rüzgar"),
        ("gentle breeze", "Tatlı rüzgar"),
        ("moderate breeze", "Orta rüzgar"),
        ("fresh breeze", "Sert rüzgar"),
        ("strong breeze", "Kuvvetli rüzgar"),
        ("near gale", "Fırtınamsı"),
        ("gale", "Fırtına"),
        ("strong gale", "Kuvvetli fırtına"),
        ("storm", "Tam fırtına"),
        ("violent storm", "Çok şiddetli fırtına"),
        ("hurricane", "Kasırga"),
        ("Midnight", "Gece yarısı"),
        ("Night", "Gece"),
        ("Dawn", "Şafak"),
        ("Morning", "Sabah"),
        ("Noon", "Öğle"),
        ("Afternoon", "İkindi"),
        ("Evening", "Akşam"),
        ("Late evening", "Gece başı"),
    ];
    let turkish = t == Tongue::Turkish;
    if let Some(&(_, tr, en)) = NAMES.iter().find(|n| n.0 == name) {
        return if turkish { tr } else { en }.into();
    }
    if let Some(minutes) = name.strip_prefix("every ").and_then(|n| n.strip_suffix(" minutes")) {
        return if turkish { format!("{minutes} dakikada bir") } else { format!("Every {minutes} minutes") };
    }
    if let Some((number, of)) = name.split_once(' ')
        && let Some(&(en, tr)) = NUMBERED.iter().find(|n| n.0 == of)
    {
        return format!("{number} · {}", if turkish { tr } else { en });
    }
    if turkish && let Some(percent) = name.strip_suffix('%') {
        return format!("%{percent}");
    }
    name.into()
}

/// What came of an action (the last part of the trainer's own key for it), and whether that is what the player wanted.
pub(super) fn done(what: &str, t: Tongue) -> (&'static str, bool) {
    let (tr, en, good) = match what {
        "healed" => ("Canın doldu.", "Healed.", true),
        "wanted_cleared" => ("Aranma temizlendi.", "Wanted level cleared.", true),
        "never_wanted_on" => ("Yıldız hiç gelmesin açık; önce onu kapat.", "Never wanted is on: turn it off first.", false),
        "wanted_set" => ("Yıldız verildi.", "Wanted level set.", true),
        "no_vehicle" => ("Önce bir araca bin.", "Get in a vehicle first.", false),
        "vehicle" => ("Araca uygulandı.", "Done on your vehicle.", true),
        "still_teleporting" => ("Işınlanma hâlâ sürüyor.", "Still teleporting.", false),
        "no_waypoint" => ("Haritada işaret yok. Önce işaret koy.", "No waypoint is set on the map.", false),
        "teleporting" => ("Işınlanıyor…", "On the way…", true),
        "teleported" => ("Vardın.", "You are there.", true),
        "no_ground" => ("Oranın zemini yüklenmedi, eski yerine döndün.", "The ground there did not load: you are back where you were.", false),
        "no_back" => ("Dönülecek bir yer yok, daha ışınlanmadın.", "There is nowhere to go back to yet.", false),
        "no_weapon" => ("Önce eline bir silah al.", "Hold a weapon first.", false),
        "weapon_cleaned" => ("Silah temizlendi.", "The weapon is clean.", true),
        "locked" => ("Araç kilitlendi.", "Vehicle locked.", true),
        "unlocked" => ("Aracın kilidi açıldı.", "Vehicle unlocked.", true),
        "no_radio" => ("Şu an radyo çalmıyor.", "No radio is playing.", false),
        "radio" => ("Sonraki şarkıya geçildi.", "Next track.", true),
        "suspect_stars" => ("Şüpheli yıldızı değişti.", "Suspect stars changed.", true),
        "screen_look" => ("Görüntü filtresi değişti.", "Screen look changed.", true),
        "too_close" => ("İşaret 150 metreden yakın, daha uzağa koy.", "The waypoint is less than 150 m away.", false),
        "nuked" => ("İşaret havaya uçtu.", "Boom.", true),
        "no_objective" => ("Haritada görev yolu yok.", "There is no mission route on the map.", false),
        "no_road" => ("Yakında yol yok.", "No road nearby.", false),
        "position_saved" => ("Yer kaydedildi.", "Place saved.", true),
        "no_saved_position" => ("Daha bir yer kaydetmedin.", "No place is saved yet.", false),
        "press_again" => ("Emin misin? Geri alınamaz; bir daha basınca harita açılır.", "It cannot be undone: press again to reveal the map.", false),
        "revealing" => ("Harita açılıyor…", "Revealing the map…", true),
        "map_revealed" => ("Harita açıldı.", "The map is revealed.", true),
        "switching" => ("Geçiş zaten sürüyor.", "A switch is already going on.", false),
        "not_now" => ("Görevde ve ara sahnede olmaz.", "Not during a mission or a cutscene.", false),
        "on_foot" => ("Önce araçtan in.", "Get out of the vehicle first.", false),
        "no_partner" => ("Diğer karakter yakında değil.", "The other one is not here.", false),
        "switched" => ("Karakter değişti.", "Switched.", true),
        "refused" => ("Oyun kabul etmedi.", "The game refused it.", false),
        "wet" => ("Islandı.", "Wet.", true),
        "dry" => ("Kurudu.", "Dry.", true),
        "profile" => ("Suç profili değişti.", "Criminal profile changed.", true),
        "no_wallet" => ("Bu karakterin daha cüzdanı yok.", "This character has no wallet yet.", false),
        "wallet_refused" => ("Oyun parayı kabul etmedi.", "The wallet refused it.", false),
        "cash_added" => ("Para eklendi.", "Money added.", true),
        "not_matched" => ("Oyunun bu sürümünde çalışmıyor.", "Not available in this build of the game.", false),
        "spawning" => ("Araç geliyor…", "The vehicle is on its way…", true),
        "spawn_not_found" => ("Araç yanında çıkmadı. Biraz açık bir yerde dene.", "The vehicle did not show up. Try it with more room.", false),
        "spawned" => ("Aracın geldi.", "Your vehicle is here.", true),
        "no_model" => ("Bu araç oyunun bu sürümünde yok.", "This build of the game has no such vehicle.", false),
        "no_load" => ("Araç zamanında yüklenmedi, bir daha dene.", "It did not load in time. Try again.", false),
        "tracker_removed" => ("Takip cihazı söküldü.", "Tracker removed.", true),
        "no_tracker" => ("Bu araçta takip cihazı yok.", "This vehicle has no tracker.", false),
        "tracker_looking" => ("Takip cihazları aranıyor, birkaç saniye sonra bir daha bas.", "Looking for the trackers: try again in some seconds.", false),
        "weapon_given" => ("Silah verildi, silah çarkında.", "It is on your weapon wheel.", true),
        "weapon_refused" => ("Oyun silahı vermedi: belki zaten sende var ya da o türden yer kalmadı.", "The game did not give it: you may have it already, or no room for more of its kind.", false),
        "loadout_given" => ("Set verildi, silahlar silah çarkında.", "The set is on your weapon wheel.", true),
        "loadout_refused" => ("Oyun setten silah vermedi: belki hepsi zaten sende.", "The game gave nothing of the set: you may have it already.", false),
        "in_vehicle" => ("Zaten bir araçtasın.", "You are in a vehicle already.", false),
        "no_vehicle_near" => ("30 metre içinde araç yok.", "No vehicle within 30 m.", false),
        "into_vehicle" => ("En yakın araca bindin.", "In the nearest vehicle.", true),
        "all_off" => ("Bütün hileler kapandı.", "Everything is off.", true),
        "not_done" => ("Olmadı.", "Not done.", false),
        _ => ("", "", true),
    };
    (if t == Tongue::Turkish { tr } else { en }, good)
}
