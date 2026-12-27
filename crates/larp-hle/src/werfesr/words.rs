//! What the F4 menu calls things, in Turkish and in English, and what the game's thread answers in the same words.
//!
//! The switches, one-shots and cheats themselves (`super::flags`, `super::cheats`) keep the short names the log has.

use larp_game::panel::Tongue;

/// An item of the menu: its id (`super::flags`' or the menu's own), its name and what it does, each in Turkish and in English.
pub(super) struct Words {
    pub id: &'static str,
    name: [&'static str; 2],
    about: [&'static str; 2],
}

impl Words {
    pub fn name(&self, t: Tongue) -> &'static str {
        self.name[usize::from(t == Tongue::English)]
    }

    pub fn about(&self, t: Tongue) -> &'static str {
        self.about[usize::from(t == Tongue::English)]
    }
}

const fn w(id: &'static str, turkish: &'static str, english: &'static str, about_turkish: &'static str, about_english: &'static str) -> Words {
    Words { id, name: [turkish, english], about: [about_turkish, about_english] }
}

static WORDS: &[Words] = &[
    // The player.
    w("god", "Ölümsüzlük", "God mode", "Karakterin hiçbir şekilde ölmez.", "Your character cannot die."),
    w("heal", "Canı ve zırhı doldur", "Fill health and armour", "Can ve zırh dolar, araçtaysan araç da tamir olur.", "Fills health and armour, and repairs the vehicle you are in."),
    w("proofs", "Hasar almasın", "Take no damage", "Kurşun, ateş, patlama, çarpma, dövüş ve boğulma işlemez.", "Bullets, fire, explosions, crashes, fists and water do nothing."),
    w("regen", "Can hızlı dolsun", "Fast healing", "Canın 10 kat hızlı yenilenir.", "Health comes back ten times faster."),
    w("ragdoll", "Yere düşmesin", "Never fall over", "Çarpınca ya da vurulunca karakter yere yığılmaz.", "Hits and crashes do not knock your character over."),
    w("armour", "Tam zırh", "Full armour", "Zırhı tamamen doldurur.", "Fills your armour."),
    w("wanted", "Aranma seviyesi", "Wanted level", "Sağ ve solla yıldız sayısını seç; bir an bekleyince uygulanır.", "Choose the number of stars; it is set after a moment."),
    w("wanted_clear", "Aranmayı temizle", "Clear wanted level", "Bütün yıldızları siler.", "Takes all stars away."),
    w("never", "Yıldız hiç gelmesin", "Never wanted", "Ne yaparsan yap yıldız gelmez.", "Whatever you do, no stars."),
    w("police_ignore", "Polis görmezden gelsin", "Police ignore you", "Polisler sana tepki vermez.", "The police do not react to you."),
    w("no_crime", "Suçlar bildirilmesin", "Crimes go unreported", "Kimse polisi aramaz.", "Nobody calls the police."),
    w("noclip", "Uçma modu", "Fly mode", "Duvarlardan geçerek uç: W A S D ile git, Space yukarı, Ctrl aşağı, Shift hızlı. Menüyü kapatınca kullanılır.", "Fly through walls: W A S D, Space up, Ctrl down, Shift faster. Close the menu to use it."),
    w("super_jump", "Süper zıplama", "Super jump", "Çok yükseğe zıplarsın. Düşerken can gitmesin istersen Hasar almasın'ı da aç.", "Jump very high. Turn on Take no damage as well to land safely."),
    w("fast_run", "Hızlı koşu", "Fast run", "Yürüme ve koşma 1,3 kat hızlanır.", "Walking and running are 1.3 times faster."),
    w("stamina", "Sınırsız dayanıklılık", "Endless stamina", "Koşarken ve yüzerken yorulmazsın.", "Never tire when running or swimming."),
    w("focus", "Sınırsız odak", "Endless focus", "Özel yetenek çubuğu hep dolu kalır.", "The special ability stays full."),
    w("moon", "Ay yerçekimi", "Moon gravity", "Yalnız senin karakterin hafifler.", "Only your character becomes light."),
    w("scale", "Oyun hızı", "Game speed", "Ağır çekim. Bir an bekleyince uygulanır.", "Slow motion; it is set after a moment."),
    w("blink", "İleri ışınlan", "Blink forward", "Baktığın yönde 25 metre ileri gidersin.", "Moves you 25 metres to where you look."),
    w("invisible", "Görünmezlik", "Invisible", "Karakterin görünmez olur.", "Your character is not seen."),
    w("ghost", "Hayalet", "Ghost", "Karakterin yarı saydam görünür.", "Your character is half see-through."),
    w("noiseless", "Kimse umursamasın", "Nobody cares", "Etraftaki insanlar yaptıklarına tepki vermez.", "People around do not react to what you do."),
    w("panic", "Herkes kaçsın", "Everybody runs", "Etraftaki herkes senden kaçar.", "Everybody around runs from you."),
    w("drunk", "Sarhoş ol", "Get drunk", "Karakterin bir süre sarhoş yürür.", "Your character walks drunk for a while."),
    w("clean_ped", "Üstünü temizle", "Clean up", "Kan, ıslaklık ve kir gider.", "Blood, water and dirt go."),
    w("explode_look", "Baktığın yeri patlat", "Explode where you look", "Baktığın yerde, en çok 25 metre ileride patlama olur.", "An explosion where you look, up to 25 metres away."),
    // Vehicles.
    w("repair", "Aracı tamir et", "Repair", "Ezikler, camlar ve motor yenilenir.", "Dents, windows and engine as new."),
    w("clean", "Aracı temizle", "Clean", "Çamur ve toz gider.", "Mud and dust go."),
    w("flip", "Aracı düz çevir", "Put on its wheels", "Ters dönen aracı tekerleklerinin üstüne koyar.", "Turns an upturned vehicle over."),
    w("engine_on", "Motoru çalıştır", "Start the engine", "Motor beklemeden çalışır.", "The engine starts at once."),
    w("unlock", "Kilitleri aç", "Unlock the doors", "Aracın kapı kilitleri açılır.", "The doors are not locked any more."),
    w("into_last_vehicle", "Son araca bin", "Into your last vehicle", "Nerede olursan ol, son bindiğin aracın sürücü koltuğuna geçersin.", "Puts you in the driver's seat of your last vehicle, wherever it is."),
    w("boost", "Hız patlaması", "Speed boost", "Araç bir anda ileri fırlar.", "The vehicle shoots forward."),
    w("top_speed", "En yüksek hızı artır", "Raise the top speed", "Aracın son hızı 1,5 katına çıkar.", "The top speed becomes 1.5 times as high."),
    w("vehicle_speed", "Güçlü motor", "Strong engine", "Araç 1,5 kat hızlı gider ve hızlanır.", "The vehicle drives and accelerates 1.5 times as fast."),
    w("vehicle_jump", "Aracı zıplat", "Jump", "Araç havaya zıplar.", "The vehicle jumps up."),
    w("vehicle_god", "Araç hasar almasın", "No damage", "Çarpma ve kurşun araca işlemez.", "Crashes and bullets do not harm the vehicle."),
    w("tyres", "Lastikler patlamasın", "Tyres never burst", "Kurşun ve diken lastiği patlatmaz.", "Neither bullets nor spikes burst them."),
    w("fuel", "Sınırsız yakıt ve nitro", "Endless fuel and nitro", "Depo ve nitro hep dolu kalır.", "Tank and nitro stay full."),
    w("seatbelt", "Emniyet kemeri", "Seat belt", "Kazada araçtan fırlamazsın.", "You are not thrown out in a crash."),
    w("radio_off", "Radyo kapalı", "Radio off", "Araç radyosu susar.", "The car radio is silent."),
    w("explode_vehicle", "Son aracı patlat", "Blow up the last vehicle", "Son bindiğin araç patlar. İçindeysen sen de patlarsın.", "Your last vehicle explodes, and you too if you are in it."),
    w("vehicles", "Araç çağır", "Get a vehicle", "Listeden seçtiğin araç önüne gelir.", "The vehicle you choose appears in front of you."),
    // Weapons.
    w("clip", "Şarjör bitmesin", "Endless magazine", "Elindeki silah hiç şarjör değiştirmez.", "The weapon in your hand never reloads."),
    w("all_ammo", "Mermi bitmesin", "Endless ammunition", "Bütün silahların mermisi sınırsız olur.", "All weapons have endless ammunition."),
    w("max_ammo", "Mermiyi doldur", "Fill the ammunition", "Elindeki silahın mermisi tamamen dolar.", "Fills up the weapon in your hand."),
    w("damage", "Güçlü atış", "Strong shots", "Mermilerin 5 kat hasar verir.", "Your bullets do five times the damage."),
    w("weapon_list", "Silah listesini yenile", "Read the weapons again", "Listeyi oyundan yeniden okur. Liste boşsa önce oyunun içine gir.", "Reads the list from the game again. Enter the world first if it is empty."),
    // Teleport.
    w("here", "Şu anki yerin", "Where you are", "Haritadaki yerin: doğu, kuzey ve yükseklik.", "Your place on the map: east, north and height."),
    w("waypoint", "Haritadaki işarete git", "To the waypoint", "Önce haritada bir yer işaretle, sonra buna bas.", "Mark a place on the map first, then press this."),
    w("lift10", "10 metre yukarı", "10 metres up", "Bir yere sıkıştıysan işe yarar.", "Helps when you are stuck."),
    w("lift50", "50 metre yukarı", "50 metres up", "Paraşütün yoksa Hasar almasın'ı aç.", "Turn on Take no damage if you have no parachute."),
    w("coop_goto", "Arkadaşının yanına git", "To your friend", "Birlikte oynarken arkadaşının yanına ışınlanır.", "Takes you to your friend in co-op."),
    w("slot", "Kayıt yeri", "Slot", "Üç kayıt yerinden birini seç.", "Choose one of the three slots."),
    w("save_spot", "Bu yeri kaydet", "Save this place", "Şu anki yerini seçili kayda yazar. Oyun kapanınca silinir.", "Puts where you are into the chosen slot, until the game is closed."),
    w("go_spot", "Kayıtlı yere git", "To the saved place", "Seçili kayıttaki yere ışınlanır.", "Takes you to the place in the chosen slot."),
    w("cities", "Şehirler", "Cities", "Leonida'nın yedi bölgesi.", "The seven regions of Leonida."),
    w("place0", "Benzersiz araçlar", "Unique vehicles", "Haritada tek olan araçların yerleri.", "Where the one-of-a-kind vehicles are."),
    w("place1", "Vice City dükkânları", "Shops of Vice City", "Silahçı, kuaför, giyim ve diğerleri.", "Guns, hair, clothes and the others."),
    w("place2", "Gizli sırlar", "Easter eggs", "Oyuna saklanmış sürprizlerin yerleri.", "Where the hidden surprises are."),
    w("place3", "Koleksiyon kartları", "Collectible cards", "Bütün kartların yerleri, takım takım.", "Where all cards are, set by set."),
    w("place4", "WAiNK tarama noktaları", "WAiNK scan points", "Taranacak 108 nokta.", "All 108 points to scan."),
    // The world.
    w("hour", "Saat", "Time", "Sağ ve solla saati seç; bir an bekleyince uygulanır.", "Choose the hour; it is set after a moment."),
    w("hour_on", "1 saat ileri", "One hour on", "Saati bir saat ileri alır.", "Moves the clock on by an hour."),
    w("hour_back", "1 saat geri", "One hour back", "Saati bir saat geri alır.", "Moves the clock back by an hour."),
    w("clock_stop", "Saati durdur", "Stop the clock", "Gün ışığı olduğu gibi kalır.", "The daylight stays as it is."),
    w("clock_go", "Saati çalıştır", "Let the clock run", "Zaman yeniden akar.", "Time goes on."),
    w("weather", "Hava", "Weather", "Sağ ve solla havayı seç; bir an bekleyince değişir.", "Choose the weather; it changes after a moment."),
    w("weather_free", "Havayı oyuna bırak", "Give the weather back", "Hava yine oyunun kendi sırasına döner.", "The weather goes its own way again."),
    w("rain", "Yağmur yağdır", "Make it rain", "Hava ne olursa olsun yağmur yağar.", "It rains whatever the weather is."),
    w("weather_cycle", "Hava kendiliğinden değişsin", "Changing weather", "Her 3 dakikada bir başka hava gelir.", "Another weather every three minutes."),
    w("lightning", "Şimşek çaktır", "Lightning", "Bir kez şimşek çakar.", "One flash of lightning."),
    w("no_traffic", "Trafik olmasın", "No traffic", "Yollarda ve kenarlarda araç kalmaz.", "No cars, moving or parked."),
    w("no_peds", "Yaya olmasın", "No people", "Sokaklar boşalır.", "The streets are empty."),
    w("no_cops", "Rastgele polis çıkmasın", "No random police", "Devriye gezen polisler gelmez.", "No police on patrol."),
    w("no_trains", "Trenleri kaldır", "Remove the trains", "Dünyadaki trenler silinir.", "Takes the trains out of the world."),
    w("clear_area", "Çevreyi temizle", "Clear the area", "50 metre içindeki araç ve insanlar gider.", "Removes cars and people within 50 metres."),
    w("low_gravity", "Düşük yerçekimi", "Low gravity", "Bütün dünyada her şey hafifler.", "Everything in the world becomes light."),
    w("reveal_map", "Haritayı aç", "Reveal the map", "Çevrendeki 4 kilometre haritada görünür.", "Shows 4 kilometres around you on the map."),
    // The character.
    w("switch", "Jason ve Lucia arasında geç", "Switch between Jason and Lucia", "Öbür karaktere geçer. O karakterin dünyada olması gerekir.", "Takes the other one, who has to be in the world."),
    w("nearest", "Yanındaki kişiye dönüş", "Become the nearest person", "15 metre içindeki en yakın insanın görünüşünü alırsın.", "Take the looks of the nearest person within 15 metres."),
    w("save_nearest", "Son dönüştüğün kişiyi kaydet", "Keep the last person", "Aşağıdaki listeye eklenir, sonra tek tuşla geri dönersin.", "Adds them to the list below, to take their looks again later."),
    w("original", "Kendi karakterine dön", "Back to your character", "İlk görünüşün geri gelir.", "Your first looks come back."),
    // Money.
    w("money1", "250.000 $ ekle", "Add $250,000", "Oyunun kendi para hilesi. Menüyü kapatınca kod girilir.", "The game's own money cheat. The code is entered once the menu is closed."),
    w("money4", "1.000.000 $ ekle", "Add $1,000,000", "Aynı hile arka arkaya 4 kez girilir. Menüyü kapatınca başlar, yaklaşık 10 saniye sürer.", "The same cheat four times. It begins once the menu is closed and takes about 10 seconds."),
    // The game's own cheats, by its names of them.
    w("playercash", "+250.000 $", "+$250,000", "", ""),
    w("playerbodyarmor", "Zırh", "Armour", "", ""),
    w("playerparachute", "Paraşüt", "Parachute", "", ""),
    w("playerspecialinfinite", "Odak hiç bitmesin", "Endless focus", "", ""),
    w("playerinvinciblefall", "Düşme hasarı yok", "No fall damage", "", ""),
    w("playerdrunk", "Sarhoş, sen ve partnerin", "Drunk, you and your partner", "", ""),
    w("playerwanted", "Aranmayı artır", "Raise the wanted level", "", ""),
    w("playerheat", "Polis takibini artır", "Raise the heat", "", ""),
    w("playerammoall", "Bütün mermiler dolu", "All ammunition", "", ""),
    w("playerammoinfinite", "Sınırsız mermi", "Endless ammunition", "", ""),
    w("playerammoinfinitebottomless", "Sınırsız mermi, şarjör değiştirmeden", "Endless ammunition, no reloading", "", ""),
    w("playerammoincendiary", "Yanıcı mermi", "Incendiary bullets", "", ""),
    w("playergrenades", "Bütün patlayıcılar", "All explosives", "", ""),
    w("playerboomstick", "Patlayan pompalı", "Exploding shotgun", "", ""),
    w("playerrocketlauncher", "Roketatar", "Rocket launcher", "", ""),
    w("playerultraforce", "Süper güç: vurduğun uçar", "Super force: who you hit flies", "", ""),
    w("vehiclerepair", "Aracı tamir et", "Repair the vehicle", "", ""),
    w("vehicleboostinfinite", "Sınırsız nitro ve yakıt", "Endless nitro and fuel", "", ""),
    w("vehicleultraforce", "Araç gücü: çarptığın uçar", "Vehicle force: what you hit flies", "", ""),
    w("worldtimeset", "Saati ileri al", "Move the clock on", "", ""),
    w("worldtimestop", "Saati durdur", "Stop the clock", "", ""),
    w("worldweather", "Havayı değiştir", "Change the weather", "", ""),
    w("worldboombottles", "Patlayan şişeler", "Exploding bottles", "", ""),
    w("worldextremesports", "Patlayan toplar", "Exploding balls", "", ""),
    w("vehiclespawnambulance", "Interstate Ambulans", "Interstate Ambulance", "", ""),
    w("vehiclespawnmobilityscooter", "Maibatsu Boomazoom (akülü scooter)", "Maibatsu Boomazoom (scooter)", "", ""),
    w("vehiclespawnflamingotube", "Şişme flamingo", "Inflatable flamingo", "", ""),
    w("vehiclespawnfiretruck", "MTL Pumper (itfaiye)", "MTL Pumper (fire engine)", "", ""),
    w("vehiclespawnmallard", "Lapwing Mallard (uçak)", "Lapwing Mallard (plane)", "", ""),
    w("vehiclespawngolfcart", "Brimstone Golfer (golf arabası)", "Brimstone Golfer (golf cart)", "", ""),
    w("vehiclespawnsanchez", "Maibatsu Sanchez (kros motoru)", "Maibatsu Sanchez (dirt bike)", "", ""),
    w("vehiclespawnseasparrow", "Nagasaki Sea Sparrow (helikopter)", "Nagasaki Sea Sparrow (helicopter)", "", ""),
    w("vehiclespawnspeeder700gt", "Speeder 700 GT (tekne)", "Speeder 700 GT (boat)", "", ""),
    w("vehiclespawnzombiebobber", "Western Zombie Bobber (motosiklet)", "Western Zombie Bobber (motorcycle)", "", ""),
];

pub(super) fn of(id: &str) -> Option<&'static Words> {
    WORDS.iter().find(|w| w.id == id)
}

/// What the game's thread and the checks say (`super::actions`, `super::weapons`): short, for the log, without Turkish letters. Here the
/// same for the menu. Longer pieces come before what is in them.
const SAID: &[(&str, &str, &str)] = &[
    ("olmadi: ", "Olmadı: ", "It did not work: "),
    ("Menu kapali: oyunun kodu bulunamadi", "Menü oyuna bağlanamadı: oyunun kodu bulunamadı", "The menu is not connected: the game's code was not found"),
    ("Durdu: bir hata oldu (logda)", "Bir hata yüzünden durdu, ayrıntısı logda", "Stopped by an error, see the log"),
    ("Oyun daha yukleniyor", "Oyun daha yükleniyor", "The game is still loading"),
    ("Bu exe'de bulunamadi", "Oyunun bu sürümünde bulunamadı", "Not found in this build of the game"),
    (" bu exe'de yok", " oyunun bu sürümünde yok", " is not in this build of the game"),
    ("oyunun silah kodu beklenen kod degil (baska surum?)", "oyunun silah kodu tanınmadı, sürüm farklı olabilir", "the game's weapon code is not the one expected (another build?)"),
    ("Oyunun silah kodu beklenen kod degil (baska surum?)", "Oyunun silah kodu tanınmadı, sürüm farklı olabilir", "The game's weapon code is not the one expected (another build?)"),
    ("oyuncu yok", "karakter şu an dünyada değil", "your character is not in the world now"),
    ("oyuncu okunamadi", "karakter okunamadı", "your character could not be read"),
    ("envanter daha hazir degil", "envanter daha hazır değil", "the inventory is not ready yet"),
    ("oyunun silah verisinde yok", "oyunun silah listesinde yok", "is not among the game's weapons"),
    ("oyun vermedi (envanter dolu ya da su an yasak)", "oyun vermedi, envanter dolu ya da şu an yasak", "the game refused it: the inventory is full, or not now"),
    ("silah verisi daha yuklenmedi (oyuna gir)", "silahlar daha yüklenmedi, önce oyunun içine gir", "the weapons are not loaded yet: enter the world first"),
    ("esya veritabani daha yuklenmedi (oyuna gir)", "silahlar daha yüklenmedi, önce oyunun içine gir", "the weapons are not loaded yet: enter the world first"),
    ("silah listesi okunamadi", "silah listesi okunamadı", "the list of weapons could not be read"),
    (" mermiyle elde", " mermiyle elinde", " rounds, in your hand"),
    (": elde", ": elinde", ": in your hand"),
    ("envantere kondu", "envanterine kondu", "put into your inventory"),
    (" silah bulundu", " silah bulundu", " weapons found"),
    ("cevre temizlendi (50 m)", "Çevre temizlendi (50 m)", "The area is clear (50 m)"),
    ("harita acildi (", "Harita açıldı (", "The map is revealed ("),
    (" nokta)", " nokta)", " points)"),
    ("arac hileleri farkli fonksiyonlari cagiriyor", "oyunun araç kodu tanınmadı", "the game's vehicle code is not the one expected"),
    ("oyunun arac spawn fonksiyonu bulunamadi", "oyunun araç kodu bulunamadı", "the game's vehicle code was not found"),
    ("tablo girdisi oyunun kodu degil", "oyunun hile kodu tanınmadı", "the game's cheat code is not the one expected"),
    ("oyunun hilesi 2 calisti", "Can ve zırh dolduruldu", "Health and armour are full"),
    ("oyunun hilesi ", "Oyunun hilesi: ", "The game's cheat: "),
    (" calisti", " çalıştı", " worked"),
    ("aranma ", "Aranma seviyesi: ", "Wanted level: "),
    (" -> ", " → ", " → "),
    ("gecersiz saat", "geçersiz saat", "no such hour"),
    ("saat anahtari yazilamadi", "saat durdurulamadı", "the clock could not be stopped"),
    ("saat durdu", "Saat durdu", "The clock stands still"),
    ("saat isliyor", "Saat işliyor", "The clock runs"),
    ("saat ", "Saat ", "Time "),
    ("bu hava tipi yok", "oyunda bu hava yok", "the game has no such weather"),
    ("hava kendiliginden: ", "Hava değişti: ", "The weather changed: "),
    ("hava tipi ", "Hava değişti, tür ", "The weather changed, type "),
    ("hava serbest", "Hava yine oyunun", "The weather is the game's again"),
    ("olumsuzluk acik", "Ölümsüzlük açık", "God mode on"),
    ("olumsuzluk kapali", "Ölümsüzlük kapalı", "God mode off"),
    ("isinlandi (", "Işınlandın (", "You are there ("),
    ("gorunur", "Karakterin görünüyor", "Your character is seen again"),
    ("gorunmez", "Karakterin görünmez", "Your character is invisible"),
    ("dusme acik", "Yere düşme yeniden açık", "Your character falls over again"),
    ("dusme kapali", "Artık yere düşmezsin", "Your character does not fall over"),
    ("sinirsiz sarjor acik", "Şarjör artık bitmez", "Endless magazine on"),
    ("sinirsiz sarjor kapali", "Şarjör yeniden biter", "Endless magazine off"),
    ("oyun hizi ", "Oyun hızı: ", "Game speed: "),
    ("oyunda bir karakter modeli degil", "oyunda böyle bir karakter yok", "is no character of the game"),
    ("karakter modeli yukleniyor", "Karakter yükleniyor", "The character is loading"),
    ("karakter modeli yuklenemedi (zaman asimi)", "karakter zamanında yüklenemedi", "the character did not load in time"),
    (" karakter modeli oyunda var", " karakter oyunda var", " characters are in the game"),
    ("karakter degisti (", "Karakter değişti (", "Your character changed ("),
    ("ucma modu kapandi", "Uçma modu kapandı", "Fly mode is off"),
    ("diger karakter su an dunyada yok", "öbür karakter şu an dünyada yok", "the other one is not in the world now"),
    ("oyun karakter degisimini kabul etmedi", "oyun karakter değişimini kabul etmedi", "the game refused the change"),
    ("diger karaktere gecildi", "Öbür karaktere geçildi", "You are the other one now"),
    ("haritada isaret (waypoint) yok", "haritada işaret yok", "there is no waypoint on the map"),
    ("isaretin yeri okunamadi", "işaretin yeri okunamadı", "the waypoint could not be read"),
    (" m ileri", " metre ileri gidildi", " metres forward"),
    ("patlama", "Patladı", "Boom"),
    ("son bindigin arac yok", "son bindiğin araç bulunamadı", "there is no last vehicle"),
    ("oyuncunun yakininda arac yok", "yakınında araç yok", "there is no vehicle near you"),
    ("arac ziplatildi", "Araç zıplatıldı", "The vehicle jumped"),
    ("araca binildi", "Araca binildi", "You are in the vehicle"),
    ("arkadasinin yanina isinlandin", "Arkadaşının yanına ışınlandın", "You are with your friend"),
    ("arkadas bekleniyor", "arkadaşın bekleniyor", "waiting for your friend"),
    ("arac ", "Araç ", "Vehicle "),
    (" istendi", " istendi", " asked for"),
    (": tamam", ": tamam", ": done"),
    (" acik", " açık", " on"),
    (" kapali", " kapalı", " off"),
];

/// A line of the game's thread in the menu's words.
pub(super) fn said(line: &str, t: Tongue) -> String {
    let mut out = line.to_owned();
    // The names of the switches and one-shots are in some of them.
    let names = super::flags::FLAGS.iter().map(|f| (f.label, f.id)).chain(super::flags::ONESHOTS.iter().map(|o| (o.label, o.id)));
    for (label, id) in names {
        if let (true, Some(words)) = (out.contains(label), of(id)) {
            out = out.replace(label, words.name(t));
        }
    }
    for &(log, turkish, english) in SAID {
        if out.contains(log) {
            out = out.replace(log, if t == Tongue::Turkish { turkish } else { english });
        }
    }
    out
}

/// A character by its model's name: `ig_` are those of the game world, `cs_` those of the scenes.
pub(super) fn character(model: &str, t: Tongue) -> String {
    let (place, name) = match model.split_once('_') {
        Some(("ig", name)) => (Some(("oyun içi", "in the world")), name),
        Some(("cs", name)) => (Some(("ara sahne", "in scenes")), name),
        Some(("player", name)) => (None, name),
        _ => (None, model),
    };
    let name = name.split('_').map(|w| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>()).collect::<Vec<_>>().join(" ");
    place.map_or(name.clone(), |(turkish, english)| format!("{name} ({})", if t == Tongue::Turkish { turkish } else { english }))
}

/// The weather, by the title's name of it.
pub(super) fn weather(name: &str, t: Tongue) -> &str {
    let (turkish, english) = match name {
        "SUNNY" => ("Güneşli", "Sunny"),
        "CLOUDS" => ("Bulutlu", "Clouds"),
        "OVERCAST" => ("Kapalı", "Overcast"),
        "MISTY" => ("Puslu", "Misty"),
        "FOG" => ("Sisli", "Fog"),
        "DRIZZLE" => ("Çiseleyen", "Drizzle"),
        "RAIN" => ("Yağmurlu", "Rain"),
        "SHOWER" => ("Sağanak", "Showers"),
        "THUNDER" => ("Fırtınalı", "Thunder"),
        other => (other, other),
    };
    if t == Tongue::Turkish { turkish } else { english }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_one_shot_and_cheat_has_words() {
        use crate::werfesr::{cheats, flags};
        for id in flags::FLAGS.iter().map(|f| f.id).chain(flags::ONESHOTS.iter().map(|o| o.id)) {
            let words = of(id).unwrap_or_else(|| panic!("{id} has no words"));
            assert!(words.name.iter().chain(&words.about).all(|w| !w.is_empty()), "{id}");
        }
        // (A cheat's car is called the same in both.)
        for cheat in cheats::CHEATS {
            assert!(of(cheat.name).is_some() || cheat.group == cheats::Group::Cars, "{}", cheat.name);
        }
        for (i, w) in WORDS.iter().enumerate() {
            assert!(!WORDS[..i].iter().any(|other| other.id == w.id), "{} twice", w.id);
        }
    }

    #[test]
    fn what_the_game_says_is_put_into_words() {
        for (line, turkish, english) in [
            ("aranma 0 -> 3", "Aranma seviyesi: 0 → 3", "Wanted level: 0 → 3"),
            ("olmadi: son bindigin arac yok", "Olmadı: son bindiğin araç bulunamadı", "It did not work: there is no last vehicle"),
            ("Araci tamir et: tamam", "Aracı tamir et: tamam", "Repair: done"),
            ("saat 05:00", "Saat 05:00", "Time 05:00"),
            ("Trafik yok acik", "Trafik olmasın açık", "No traffic on"),
        ] {
            assert_eq!((said(line, Tongue::Turkish).as_str(), said(line, Tongue::English).as_str()), (turkish, english));
        }
    }
}
