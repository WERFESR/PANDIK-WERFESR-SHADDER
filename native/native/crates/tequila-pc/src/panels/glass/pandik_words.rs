//! What the menu calls the Port's options, places and people, and the game's own cheats, in Turkish and in English.
use larp_game::panel::Tongue;

/// An option: its key, its name and what it does, each in Turkish and in English.
type Option_ = (&'static str, [&'static str; 2], [&'static str; 2]);

const OPTIONS: &[Option_] = &[
    ("super_jump", ["Süper zıplama", "Super jump"], ["Çok yükseğe zıplarsın. Düşerken canın gitmesin istersen Düşünce can gitmesin'i de aç.", "Jump very high. Turn on No fall damage as well to land safely."]),
    ("fast_run", ["Hızlı koşu", "Fast run"], ["Yürüme ve koşma 1,3 kat hızlanır.", "Walking and running are 1.3 times as fast."]),
    ("moon", ["Ay yerçekimi", "Moon gravity"], ["Yalnız senin karakterin hafifler.", "Only your character becomes light."]),
    ("no_crime", ["Suçlar bildirilmesin", "Crimes go unreported"], ["Kimse polisi aramaz.", "Nobody calls the police."]),
    ("panic", ["Herkes kaçsın", "Everybody runs"], ["Etraftaki herkes senden kaçar.", "Everybody around runs from you."]),
    ("endless_magazine", ["Şarjör bitmesin", "Endless magazine"], ["Elindeki silah hiç şarjör değiştirmez.", "The weapon in your hand never reloads."]),
    ("strong_engine", ["Güçlü motor", "Strong engine"], ["Araç 1,5 kat hızlı gider ve hızlanır.", "The vehicle drives and accelerates 1.5 times as fast."]),
    ("low_gravity", ["Düşük yerçekimi", "Low gravity"], ["Bütün dünyada her şey hafifler.", "Everything in the world becomes light."]),
    ("clock_stopped", ["Saat dursun", "The clock stands still"], ["Gün ışığı olduğu gibi kalır.", "The daylight stays as it is."]),
    ("game_speed", ["Oyun hızı", "Game speed"], ["Ağır çekim. Bütün hileleri kapat bunu da normale döndürür.", "Slow motion. All switches off makes it normal again too."]),
    ("slot", ["Kayıt yeri", "Slot"], ["Üç kayıt yerinden birini seç.", "Choose one of the three slots."]),
    ("armour", ["Tam zırh", "Full armour"], ["Zırhı tamamen doldurur.", "Fills your armour."]),
    ("drunk", ["Sarhoş ol", "Get drunk"], ["Karakterin bir süre sarhoş yürür.", "Your character walks drunk for a while."]),
    ("clean_up", ["Üstünü temizle", "Clean up"], ["Kan, ıslaklık ve kir gider.", "Blood, water and dirt go."]),
    ("explode_look", ["Baktığın yeri patlat", "Explode where you look"], ["Baktığın yönde, 25 metre ileride patlama olur.", "An explosion 25 metres away where you look."]),
    ("max_ammo", ["Mermiyi doldur", "Fill the ammunition"], ["Elindeki silahın mermisi tamamen dolar.", "Fills up the weapon in your hand."]),
    ("top_speed", ["En yüksek hızı artır", "Raise the top speed"], ["Aracın son hızı 1,5 katına çıkar.", "The top speed becomes 1.5 times as high."]),
    ("vehicle_jump", ["Aracı zıplat", "Jump"], ["Araç havaya zıplar.", "The vehicle jumps up."]),
    ("last_vehicle", ["Son araca bin", "Into your last vehicle"], ["Nerede olursan ol, son bindiğin aracın sürücü koltuğuna geçersin.", "Puts you in the driver's seat of your last vehicle, wherever it is."]),
    ("explode_vehicle", ["Son aracı patlat", "Blow up the last vehicle"], ["Son bindiğin araç patlar. İçindeysen sen de patlarsın.", "Your last vehicle explodes, and you too if you are in it."]),
    ("no_trains", ["Trenleri kaldır", "Remove the trains"], ["O an haritada olan trenler gider.", "The trains there are now go."]),
    ("lightning", ["Şimşek çak", "Lightning"], ["Gökyüzünde bir şimşek çakar.", "A flash in the sky."]),
    ("hour_on", ["1 saat ileri", "One hour on"], ["Saati bir saat ileri alır.", "Moves the clock on by an hour."]),
    ("hour_back", ["1 saat geri", "One hour back"], ["Saati bir saat geri alır.", "Moves the clock back by an hour."]),
    ("blink", ["Baktığın yöne 25 metre", "25 metres to where you look"], ["Baktığın yönde 25 metre ileri gidersin. Araçtaysan aracınla.", "Moves you 25 metres to where you look, with your vehicle if you are in one."]),
    ("lift_10", ["10 metre yukarı", "10 metres up"], ["Bir yere sıkıştıysan işe yarar.", "Helps when you are stuck."]),
    ("lift_50", ["50 metre yukarı", "50 metres up"], ["Paraşütün yoksa Düşünce can gitmesin'i aç.", "Turn on No fall damage if you have no parachute."]),
    ("save_slot", ["Bu yeri kaydet", "Save this place"], ["Şu anki yerini seçili kayda yazar. Oyunu kapatıp açınca da durur.", "Puts where you are into the chosen slot. It is there the next time too."]),
    ("go_slot", ["Kayıtlı yere git", "To the saved place"], ["Seçili kayıttaki yere ışınlanır.", "Takes you to the place in the chosen slot."]),
    ("nearest_person", ["En yakın kişiye dönüş", "Become the nearest person"], ["15 metre içindeki en yakın kişinin görünüşünü alırsın. O kişi listeye de eklenir. Görevdeyken yapma.", "You get the looks of whoever is nearest, within 15 metres, and they join the list. Not during a mission."]),
    ("own_looks", ["Kendi görünüşüne dön", "Your own looks again"], ["Jason ya da Lucia, ilk hâlin neyse ona dönersin.", "Jason or Lucia, whoever you were at first."]),
];

fn of(t: Tongue, words: [&'static str; 2]) -> &'static str {
    words[usize::from(t == Tongue::English)]
}

/// The name of an option, and what it does.
pub(super) fn option(key: &str, t: Tongue) -> (&'static str, &'static str) {
    OPTIONS.iter().find(|o| o.0 == key).map_or(("", ""), |o| (of(t, o.1), of(t, o.2)))
}

/// The name of a list of places, and what is in it.
pub(super) fn list(key: &str, t: Tongue) -> (&'static str, &'static str) {
    const LISTS: &[Option_] = &[
        ("cities", ["Şehirler", "Cities"], ["Leonida'nın yedi bölgesi.", "The seven regions of Leonida."]),
        ("unique_vehicles", ["Benzersiz araçlar", "Unique vehicles"], ["Haritada tek olan araçların yerleri.", "Where the one-of-a-kind vehicles are."]),
        ("shops", ["Vice City dükkânları", "Shops of Vice City"], ["Silahçı, kuaför, giyim ve diğerleri.", "Guns, hair, clothes and the others."]),
        ("easter_eggs", ["Gizli sırlar", "Easter eggs"], ["Oyuna saklanmış sürprizlerin yerleri.", "Where the hidden surprises are."]),
        ("cards", ["Koleksiyon kartları", "Collectible cards"], ["Bütün kartların yerleri, takım takım.", "Where all cards are, set by set."]),
        ("waink", ["WAiNK tarama noktaları", "WAiNK scan points"], ["Taranacak 108 nokta.", "All 108 points to scan."]),
    ];
    LISTS.iter().find(|l| l.0 == key).map_or(("", ""), |l| (of(t, l.1), of(t, l.2)))
}

/// A person, by the name of the model.
pub(super) fn person(model: &str, t: Tongue) -> String {
    let (place, name) = match model.split_once('_') {
        Some(("ig", name)) => (Some(["oyun içi", "in the world"]), name),
        Some(("cs", name)) => (Some(["ara sahne", "in scenes"]), name),
        Some(("player", name)) => (None, name),
        _ => (None, model),
    };
    let word = |w: &str| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>();
    let name = name.split('_').map(word).collect::<Vec<_>>().join(" ");
    place.map_or_else(|| name.clone(), |place| format!("{name} ({})", of(t, place)))
}

/// What came of an action, and whether that is what the player wanted.
pub(super) fn done(what: &str, t: Tongue) -> (&'static str, bool) {
    let (words, good) = match what {
        "armour" => (["Zırhın doldu.", "Your armour is full."], true),
        "drunk" => (["Sarhoş oldun.", "You are drunk."], true),
        "clean" => (["Üstün temizlendi.", "You are clean."], true),
        "ammo" => (["Mermi doldu.", "Ammunition is full."], true),
        "trains" => (["Trenler kaldırıldı.", "The trains are gone."], true),
        "lightning" => (["Şimşek çaktı.", "Lightning."], true),
        "explosion" => (["Patladı.", "Boom."], true),
        "no_last_vehicle" => (["Son bindiğin bir araç yok ya da çok uzakta kaldı.", "There is no vehicle you were in last, or it is gone."], false),
        "in_last_vehicle" => (["Son aracındasın.", "In your last vehicle."], true),
        "clock" => (["Saat değişti.", "The clock moved."], true),
        "nobody" => (["15 metre içinde kimse yok.", "Nobody within 15 metres."], false),
        "own_already" => (["Zaten kendi görünüşündesin.", "You look like yourself already."], false),
        "model_loading" => (["Görünüş yükleniyor…", "The looks are loading…"], true),
        "no_person" => (["Bu kişi oyunun bu sürümünde yok.", "This build of the game has no such person."], false),
        "model_late" => (["Görünüş zamanında yüklenmedi, bir daha dene.", "It did not load in time. Try again."], false),
        "became" => (["Görünüşün değişti.", "Your looks changed."], true),
        _ => (["", ""], true),
    };
    (of(t, words), good)
}

/// One of the game's own cheats: its name, its code and how many times that is entered.
pub(super) struct Cheat {
    pub(super) name: [&'static str; 2],
    pub(super) code: &'static str,
    pub(super) times: usize,
}

const fn c(turkish: &'static str, english: &'static str, code: &'static str) -> Cheat {
    Cheat { name: [turkish, english], code, times: 1 }
}

/// The game's cheats, by what they are for. (Their codes are the Port's list.)
pub(super) const CHEATS: &[([&str; 2], &[Cheat])] = &[
    (["Para", "Money"], &[c("250.000 $ ekle", "Add $250,000", "URDLULDR"), Cheat { name: ["1.000.000 $ ekle", "Add $1,000,000"], code: "URDLULDR", times: 4 }]),
    (
        ["Oyuncu", "Player"],
        &[
            c("Zırh", "Armour", "DULUUUUUDD"),
            c("Paraşüt", "Parachute", "RULURULUR"),
            c("Odak hiç bitmesin", "Endless focus", "DUUDUDUDUR"),
            c("Düşme hasarı yok", "No fall damage", "DUUUUUUUD"),
            c("Sarhoş, sen ve partnerin", "Drunk, you and your partner", "ULRUULRULR"),
            c("Aranmayı artır", "Raise the wanted level", "LDRDURU"),
            c("Polis takibini artır", "Raise the heat", "LDRDUDU"),
        ],
    ),
    (
        ["Silah ve mermi", "Weapons and ammunition"],
        &[
            c("Bütün mermiler dolu", "All ammunition", "DURDLLUUDL"),
            c("Sınırsız mermi", "Endless ammunition", "DURDLLUDDD"),
            c("Sınırsız mermi, şarjör değiştirmeden", "Endless ammunition, no reloading", "DURDLLUDDU"),
            c("Yanıcı mermi", "Incendiary bullets", "DURDLDURDD"),
            c("Bütün patlayıcılar", "All explosives", "RULURULUL"),
            c("Patlayan pompalı", "Exploding shotgun", "DURDLDURDL"),
            c("Roketatar", "Rocket launcher", "RULURULUU"),
            c("Süper güç: vurduğun uçar", "Super force: who you hit flies", "DULLRDDUD"),
        ],
    ),
    (
        ["Araç", "Vehicle"],
        &[
            c("Aracı tamir et", "Repair the vehicle", "RDDRDRRD"),
            c("Sınırsız nitro ve yakıt", "Endless nitro and fuel", "RDDRDRRL"),
            c("Araç gücü: çarptığın uçar", "Vehicle force: what you hit flies", "DULLRDLUD"),
        ],
    ),
    (
        ["Dünya", "World"],
        &[
            c("Saati ileri al", "Move the clock on", "DRUDRUU"),
            c("Saati durdur", "Stop the clock", "DRUDRUL"),
            c("Havayı değiştir", "Change the weather", "DRUDRUR"),
            c("Patlayan şişeler", "Exploding bottles", "DULLRDDUL"),
            c("Patlayan toplar", "Exploding balls", "DULLRDDUR"),
        ],
    ),
    (
        ["Araç çağırma", "Vehicles to get"],
        &[
            c("Interstate Ambulans", "Interstate Ambulance", "LURDLRRR"),
            c("Airboat 09", "Airboat 09", "LURDLDUR"),
            c("Bravado Banshee", "Bravado Banshee", "LURDLRUL"),
            c("Tuff BMX", "Tuff BMX", "LURDLLUR"),
            c("Maibatsu Boomazoom (akülü scooter)", "Maibatsu Boomazoom (scooter)", "LURDLLUL"),
            c("Nagasaki Carbon RS", "Nagasaki Carbon RS", "LURDLLUU"),
            c("'65 Vapid Dominator", "'65 Vapid Dominator", "LURDLRLR"),
            c("Progen Emerus", "Progen Emerus", "LURDLRUR"),
            c("Şişme flamingo", "Inflatable flamingo", "LURDLDUD"),
            c("MTL Pumper (itfaiye)", "MTL Pumper (fire engine)", "LURDLRRU"),
            c("Vapid Stanier G2 (taksi)", "Vapid Stanier G2 (taxi)", "LURDLRRL"),
            c("Hauners P-996 LAZER (jet)", "Hauners P-996 LAZER (jet)", "LURDLUUD"),
            c("HVY Bulldozer", "HVY Bulldozer", "LURDLRRD"),
            c("Lapwing Mallard (uçak)", "Lapwing Mallard (plane)", "LURDLUUU"),
            c("Brimstone Golfer (golf arabası)", "Brimstone Golfer (golf cart)", "LURDLRUD"),
            c("Hauners Rhino (tank)", "Hauners Rhino (tank)", "LURDLRLU"),
            c("Maibatsu Sanchez (kros motoru)", "Maibatsu Sanchez (dirt bike)", "LURDLLRU"),
            c("Nagasaki Sea Sparrow (helikopter)", "Nagasaki Sea Sparrow (helicopter)", "LURDLUUR"),
            c("Speeder 700 GT (tekne)", "Speeder 700 GT (boat)", "LURDLDUU"),
            c("Truffade Thrax", "Truffade Thrax", "LURDLRUU"),
            c("Western Zombie Bobber (motosiklet)", "Western Zombie Bobber (motorcycle)", "LURDLLUD"),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trainer::pandik;

    #[test]
    fn everything_has_a_name_in_both_languages() {
        for t in [Tongue::Turkish, Tongue::English] {
            for (id, _) in pandik::ITEMS {
                assert!(!option(id, t).0.is_empty() && !option(id, t).1.is_empty(), "{id}");
            }
            for l in (0..pandik::PLACE_LISTS).map(pandik::list_name).chain(["cities"]) {
                assert!(!list(l, t).0.is_empty(), "{l}");
            }
        }
        assert_eq!(OPTIONS.len(), pandik::ITEMS.len());
        assert_eq!(person("ig_dre_quan", Tongue::Turkish), "Dre Quan (oyun içi)");
        assert_eq!(person("player_lucia", Tongue::English), "Lucia");
    }

    #[test]
    fn a_cheats_code_is_directions_and_its_own() {
        let all: Vec<_> = CHEATS.iter().flat_map(|g| g.1).collect();
        for cheat in &all {
            assert!(cheat.code.len() >= 7 && cheat.code.bytes().all(|b| b"UDLR".contains(&b)), "{}", cheat.name[1]);
            assert!(cheat.times <= 4);
        }
        let own: std::collections::HashSet<_> = all.iter().map(|c| (c.code, c.times)).collect();
        assert_eq!(own.len(), all.len());
        assert_eq!(all.len(), 46);
    }
}
