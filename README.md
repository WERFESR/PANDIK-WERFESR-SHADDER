# PANDİK

Oyun dosyalarını kullanıcının kendisinin sağladığı bir Xbox Series uyumluluk katmanı: GTA VI'nın Xbox Series 1.0.2.1 sürümünü Windows'ta çalıştırır. Pakette iki sürüm var: açık kaynak larp soyundan bir motorla çalışan **Xbox portu** ve oyunu Windows programı olarak çalıştıran **PC (Native) sürümü** (bkz. Emeği geçenler). Üstlerine cam tasarımlı menülerimiz (F4, F9, F10), PANDİK launcher'ları ve isteğe bağlı performans ayarları eklendi.

> **Bu repoda oyun dosyası, oyun kodu ya da oyuna ait içerik yoktur.** Oyunun kendi kopyanız gerekir. Oyunun geliştiricisi ya da yayıncısıyla bir bağı yoktur. Yalnız tek oyunculu kullanım içindir.

**English:** [what it is and how it works](#english) · [status](#status) · [playtest and measurements](#playtest-and-measurements)

**Oyun bitirildi:** hikaye sonuna kadar oynandı (PANDİK'in kendi bildirimi; hangi sürümde bitirildiği henüz yazılmadı).

## Neler var

**Motor:** DLSS, FSR ve XeSS ile görüntü büyütme ve kare üretimi (XeSS kare üretimi NVIDIA ve AMD kartlarda da 3x/4x). Ekran kartı belleğine göre ayarlanan doku ve ray tracing bütçeleri, kalabalık ve trafik yoğunluğu, ekran efektleri ve birinci şahıs görüş açısı. Mavi tema ve logo.

**PANDİK launcher** (`paket/bin/launcher.ps1`, `PANDIK-LAUNCHER.cmd`)
- Bütün grafik ayarları, tuşlar ve paket ayarları tek yerde. Oyunun ayar listesi motorun kendisinden okunur.
- **Motor sekmesi:** ekran kartı kademesi, bellek ve akış, doku, ray tracing, düzeltmeler, performans.
- **Hazır ayarlar:**
  - Kart kademeleri: 6 GB akıcı, 6 GB en yüksek FPS, 8-12 GB yüksek, 16 GB+ ultra
  - Doğal görüntü, Konsol birebir
  - En yüksek FPS, Dengeli, Görüntü kalitesi, Zayıf bilgisayar, Patates
- **Diğerleri:** tahmini FPS, sorun kontrolleri, tek tıkla log toplama, DLSS modeli seçimi, MFG Unlocker desteği (pakete dahil değil), Türkçe yama desteği.
- **Kontroller:** 39 kontrolün hepsi Türkçe; launcher ile oyundaki F10 aynı tuş dosyasını (`bin\bindings.ini`) kullanır. Tuş resimleri sabit ya da son basılan cihaza göre anlık değişir.
- **DLSS 5 ayarları:** MFG Unlocker'ın bütün DLSS 5 ayarları Türkçe, hazır görünümlerle.
- **Bilgisayarına göre otomatik ayar:** yeni kurulumda launcher ekran kartını, RAM'i, işlemciyi ve diskleri inceler; görüntüyü ve performans ayarlarını kendisi seçer. Sonradan tek tıkla yeniden yapılır.
- **Performans ve takılma ayarları:** her biri ayrı ayrı açılıp kapanır.
- **DLSS 5 seçimi:** motorun içindeki yerleşik DLSS 5 (MFG Unlocker ve ReShade olmadan, model boyutu %100/75/50/25) ya da DLSS 5 Uplift; tek kartta, ikisi aynı anda açılmaz.
- **Güncellemeler ve sürümler:** launcher açılışta GitHub'daki yeni sürümü haber verir ve tek tıkla günceller (zip'in SHA-256'sı kontrol edilir, değişen dosyalar yedeklenir; ayarlar, tuşlar, kayıtlar ve modlar korunur). **Sürümler** sayfasından istenen sürüme geçilir; `SURUM-DEGISTIR.cmd` aynısını konsoldan yapar.
- **Logları analiz et ve ayarla:** son oyunun logundan takılma ve FPS düşüşünün sebebini bulur, çözecek ayarı tek tek sorar ve onaylanırsa uygular. PC kurulumu sayfası disk, RAM, sürücü ve eklenti sorunlarını da gösterir.
- **Discord:** isteğe bağlı "GTA VI oynuyor" durumu; altında oyundan okunan bilgi (karakter, araç, hız, aranma, saat).

**v3.4'te neler var**
- **Mods sayfası ve Kahraman E (iki launcher'da da, kapalı gelir):** soldaki **Mods** sekmesinden açılır. Oyunda N ile siyah pelerinli, kendi çizdiğimiz bir kahramana dönüşürsün: uçuş, göz ışını, dondurucu nefes, süper hız, yumruk, tutup fırlatma. Pelerin kendi kumaş fiziğiyle savrulur. Pakette oyunun hiçbir dosyası yok: kahramanın modeli ilk açışta sizin oyununuzdan, sizin bilgisayarınızda hazırlanır. Ayrıntı: [kahraman/](kahraman/README.md).
- **Mod dosyaları:** kendi modlarınızı açıp kapattığınız sayfanın yeni adı.
- **Dokular (Native):** dokular boş RAM azken de ekran kartındaki yere göre tutulur; 16 GB RAM'li bilgisayarda eski kural onları neredeyse her karede kısıyordu. "Çevreyi önceden netleştir" artık 200 metre. Hızlı sürerken görünen dokular en son bırakılır (iki sürümde de).
- **Takılmalar (Native):** Windows'u geliştirici kipinde olanlarda sürücünün shader önbelleği kapanıyordu ve her shader her açılışta baştan derleniyordu (68 ms yerine 3,5 ms); artık açık kalıyor. Daha önce çizilen shader'lar ilk çizimden önce belleğe okunur.
- **Disk durunca beklenmez (iki sürümde de):** açılmış dokuların diski bir an cevap vermezse doku oyunun kendi dosyasından okunur; yan yana parçalar tek okumada gelir.
- **Yumuşak geliş (iki sürümde de) ve akıcı yükleme (Native):** yeni yüklenen ev, ağaç ve dokular yaklaşık 0,3 saniyede belirir. Native'in hazır ayarları yeri olan bilgisayarda ikisini de açar; Port'ta kapalı gelir.

**v3.3.1:** v3.3'ün yeni kurulumunda Port sürümü "not an option: light_probes" diyerek açılmıyordu, düzeltildi. Motorlar v3.3 ile aynıdır.

**v3.3'te neler var**
- **Ağaç ve binaların iki hâli (iki sürümde de, ayar: "Çevreyi önceden netleştir", kapalı gelir):** oyun bir şeyin net dokusunu ancak o şey ekrana girince istiyor; kamerayı çevirince önce kaba hâli, sonra neti görünüyordu. Açıkken çevredeki 120 metre, hangi yöne bakılırsa bakılsın önceden netleşir. Ekran kartı, RAM ya da disk zorlanınca mesafe kendiliğinden kısalır.
- **Araba altı gölgesi (iki sürümde de, ayar: "Araba altı gölgesi karıncalanmasın", kapalı gelir):** DLSS, FSR ve XeSS oyunu küçük çizdirince gölgeyi veren ışık ölçümü dörtte bire kadar düşüyordu; tam boydaki sıklığa çıkar. Hesapla karede 1,5-4 ms ister, tam boyda bir şey değiştirmez.
- **Kare üretimi (iki sürümde de açık):** oyunun haber vermediği kamera kesmeleri ve uzun duraklamalar tanınır, iki ayrı sahnenin arasına kare üretilmez.
- **FSR kare üretiminde hareketli gölgeler (Native, kapalı gelir):** üretilen karede arabanın gölgesi arabayla birlikte ilerler.
- **Bilgisayarına göre dört hazır ayar (Native):** Önerilen, En iyi görüntü, En akıcı, En az gecikme. Launcher ekran kartını, işlemciyi, RAM'i, diski ve varsa son oturumlarını okur; her kartta tahmini FPS yazar.

**v3.2'de neler var**
- **Port modları Native'de:** `bin\mods` klasöründeki `.dll` ve `.asi` modları iki sürüm de kendiliğinden yükler. Motor oyunu modlara konsoldaki adıyla ve boyutuyla gösterir; bunlar olmadan birçok mod yükleniyor ama oyunu tanımayıp kapanıyordu.
- **Modlar sayfası (iki launcher'da da):** modları tek tek ya da hepsini birden aç kapa. Native'de "Modları kontrol et" modları oyuna girmeden dener; oyun bir mod yüzünden açılmazsa launcher söyler ve modsuz açmayı önerir.
- **Homestead kayıtları** oyun kayıtları gibi iki sürümde ortaktır.
- **Düzenli takılma teşhisi (Port):** birkaç saniyede bir gelen uzun takılmalarda oyunun içinde hangi modun çalıştığını motor günlüğe yazar, "Logları analiz et ve ayarla" söyler.
- **RAM dolunca (Port):** sürücünün shader dosyaları, doku ayarlarından biri açıkken oyun sırasında da geri verilir.

**v3.1'de neler var**
- **Geç netleşen dokular ve sonradan beliren parçalar (iki sürümde de, ayrı ayrı açılan dört ayar):** sebepleri oyunun kendi yükleme kurallarında bulundu.
  - *Dokuları elde tut:* oyun, yarım saniye görünmeyen dokuyu yer olsa da atıyordu; yer varken 15 saniye tutulur.
  - *Dokuları ekrandaki boyuta göre yükle:* DLSS, FSR ve XeSS ile dokular küçük çizilen görüntüye göre yükleniyordu.
  - *Hızlı sürerken de netleştir:* oyun 100 km/sa üstünde küçük şeylerin dokusunu netleştirmiyor.
  - *Sahnedeki şeyler geç gelmesin:* ağaçları, araba parçalarını ve binaları sahneye koyan iş parçacığı geç kaldıkça öne alınır.
- **Zemin (Native'de kendiliğinden, Port'ta "Dokular daha çabuk netleşsin" ile):** oyun zemini kendi önbelleğine bir kez çiziyor ve dokular sonradan gelince yenilemiyordu; artık yeniden çizilir.
- **RAM dolunca (Native):** ekran kartı sürücüsünün bellekte duran shader dosyaları, doku ayarlarından biri açıkken oyun sırasında da geri verilir.
- **Kare üretimi gecikmesi:** XeSS ile oyun artık tuşları okumadan önce bekletilir (iki sürümde de). Native'de Frame Warp her gösterilen kareyi son kamera yönüne çevirir (deneysel, kapalı gelir).
- **Native'de seçilen çözünürlük uygulanıyor:** v3.0'da launcher'daki çözünürlük motora gitmiyordu, çıkış hep 4K'ydı. DLSS INT8 de MFG Unlocker olmadan kare üretir.
- **Native'e Port'tan geçenler:** oyun dosyalarını doğrudan okuma, RAM koruması, ekran kartı belleği ayırma, Discord, Türkçe yama, başarımlar, oturum geçmişi, ayrıntılı günlükler; F4'te 31 yeni seçenek, 645 yer, karakterler ve oyunun kendi hileleri.
- **Çökme korumaları:** oyunun kesin kapandığı on yer daha korunur (iki sürümde de açık).
- **F4:** uçma, ileri ışınlanma ve patlatma artık baktığın yöne gider (Port'ta hep kuzeye gidiyordu).

**v3.0'da neler var**
- **PC (Native) sürümü:** `PANDIK Launcher Native.bat`. Kendi PC programını ve shader paketini sizin oyun dosyalarınızdan, sizin bilgisayarınızda yapar (yaklaşık 5 GB). Ayarları ve shader'ları Port'tan ayrı, oyun kayıtları ortak ve yedekli.
- **Cam tasarımlı menüler:** F4, F9 ve F10 iki sürümde de aynı görünür; Türkçe ve İngilizce, fareyle kullanılır.
- **Görüntü seviyeleri:** Çok düşükten Çok yükseğe beş seviye ve Özel; launcher'da ve F10'da. Uygulamadan önce sorar, kendi ayarlarınızı saklar.
- **Shader'ları hazırla düğmesi:** eksik shader'ları oyunu açmadan derler, kalan süreyi gösterir.
- **Dokular daha çabuk netleşsin (Native'de kendiliğinden; Port'ta ayar, kapalı gelir):** oyunun karede 5 doku sınırı FPS'e ve ekran kartındaki boş belleğe göre artar, okumalar oyunun istediği sırayla yapılır, yüklemeler karelere bölünür, iş yığılınca iki düşük öncelikli işçi yardıma gelir.
- **Objelerin belirme mesafesi:** Port'ta oyun bu değeri her seferinde 1'e çeviriyordu, ayar yalnız çimleri etkiliyordu; artık tutuluyor.
- **Native düzeltmeleri:** ışın izleme kalitesi art arda değişince çökme, her açılışta 15-20 saniyelik gereksiz shader kontrolü.
- **Port korumaları:** kesin çökme olan üç yer, Intel'de olmayan konsol komutları, AMD düzeltmeleri, 3-12 GB kartlarda bellek ayırma (son üçü ayrı ayrı açılır).

**v2.7'de neler var**
- **Güneş gölgeleri daha ucuz:** iki gölge programı ekran kartında üçte bir sürede bitiyor (Port Gellhorn'da 6,2 ms yerine 1,9 ms). Aynı yerde kare 76,7 ms'den 71,3 ms'ye indi. Ayarı yok, herkeste açık.
- **Elle yazılmış hızlı shader'lar (isteğe bağlı):** sis, dolaylı ışık ve yansıma hesaplarından sekizi, Coroq projesinin elle yazılmış sürümleriyle çalışır. Sekizi karede 5,6-7,4 ms yerine 4,5 ms sürer; kartın toplam işi en çok 1 ms azalır, FPS farkı ölçülmedi.
- **Dokuları beklemeden kopyala (isteğe bağlı):** sürüşte kart karede 7,9 ms yerine 5,3 ms boş durur; kare ortalama 1 ms kısaldı, bu fark ölçüm payı içinde.
- **Shader önbelleği korunur:** v2.6.1'den gelenlerde çevrilmiş shader'lar baştan çevrilmez, yalnız değişen programlar yenilenir.
- **F4 menüsündeki havalar düzeltildi:** listedeki dokuz havadan beşi oyunda yoktu, seçince bir şey olmuyordu. Artık hepsi oyunun kendi hava adları.

**v2.6.1'de neler var**
- **Donmalar (RAM'i 24 GB'tan az olan bilgisayarlar):** oyun dosyaları artık konsoldaki gibi, Windows'un dosya önbelleğine girmeden okunabiliyor. Eskiden bu dosyalar dolu RAM'i sıkıştırıyor, Windows oyunun kendi belleğini diske atıyor ve oyun onu beklerken donuyordu. Aynı yolda, dünyaya girdikten sonra 150 ms'yi geçen kareler: 8 kare / 3,6 sn yerine üç turda 3 kare / 0,5 sn, 1 kare / 0,2 sn ve 0 kare (16 GB RAM).
- Yeni kurulumda kendiliğinden açılır. Eski kurulumda "Oyun dosyalarını RAM'i doldurmadan oku" ayarını aç ya da "Logları analiz et ve ayarla" düğmesine bas.
- **v2.6 hatası düzeltildi:** "RAM taşınca HDD yerine SSD kullan" açıkken dünyaya girerken SSD'ye 2,3 GB'a kadar gereksiz veri yazılabiliyor ve oyun donabiliyordu.

**v2.6'da neler var**
- **Ayarlar kendiliğinden:** yeni kurulumda launcher bilgisayarı bir kez inceler ve akıcı kalan en güzel görüntüyü seçer. Eski kurulumlarda ayarlara dokunulmaz; "Otomatik (bu PC)" hazır ayarıyla istenince yapılır.
- **Takılmalar (RAM'i 16 GB olan ve sayfa dosyası HDD'de duran bilgisayarlar):** beş yeni ayar, HDD'yi beklemeyi azaltır. Aynı 81 saniyelik yolda 150 ms'yi geçen kareler toplam 32,7 saniyeden 4-11 saniyeye indi.
  - NVIDIA'nın shader deposunu SSD'de tut
  - Shader hatlarını RAM'de tut
  - RAM taşınca HDD yerine SSD kullan
  - Üstüne yazılacak belleği diskten geri okuma
  - Yalnızca son oyunlarda kullanılan shader'ları hazırla

**v2.5'te neler var**
- **Gerçek konsol görüntüsü:** dört yeni hazır ayar. Gerçek Series S (720p çizim, 1080p çıkış), Gerçek Series X ve PS5 görüntüsü (1440p çizim, 4K çıkış), PS5 Pro görüntüsü (aynısı, ray tracing gölgelerle). Grafik ayarları oyunun kendi konsol değerleridir.
- **Doku bütçesi:** dokular konsoldaki kadar yer alabilir (Series X 1.855 MB; 8-12 GB kademesinde 952 MB'tı). Uzaktaki çamurlu dokular için, 10 GB ve üstü kartlarda.
- **Diske atılan belleği geri yükleme yenilendi (isteğe bağlı):** v2.4'teki hâli diske tek seferde çok istek basıp kendisi donma yapabiliyordu. Artık küçük parçalarla okur ve okuduğunu bellekte tutar.
- **Shader hatlarını açılışta sürücüye tanıtma** ve **5 kayıt iş parçacığı** seçenekleri (isteğe bağlı, deneysel).
- **Ölçüm araçları (isteğe bağlı):** ekran kartının süresini işe göre yazan ölçüm ve donma anında bütün iş parçacıklarının nerede beklediğini yazan kayıt.

**v2.4'te neler var**
- **F10 ve F4 menüleri fareyle kullanılır:** tekerlek kaydırır, tık seçer, `<` `>` okları değeri değiştirir, sağ tık geri döner. Sekmeler, kaydırma çubuğu ve kapatma da tıklanır.
- **Başarımlar (isteğe bağlı):** oyunun kendi başarım bildirimleri internetsiz yakalanır; launcher'da 55 başarımlık Türkçe sayfa.
- **RAM:** motorun ve sürücünün tuttuğu bellek azaldı (menüde 6.629 MB'tan 5.571 MB'a, isteğe bağlı); diske atılan oyun belleği boş RAM varken arka planda geri okunabilir.
- **Çökme ve donma korumaları (SHADDER v11.5, isteğe bağlı):** 7 koruma, her yer yazılmadan önce baytlarıyla kontrol edilir.
- **Görüntü (VODKA 0.9, isteğe bağlı):** gece uzaktaki pencerelerin yanıp sönmesi ve saçların bir an griye dönmesi için iki düzeltme.
- **NVIDIA NIS** üçüncü keskinleştirme seçeneği.
- **Ayrıntılı loglar (isteğe bağlı):** her takılmayı o saniyede bilgisayarın ne yaptığıyla eşleştirip rapor yazar.

**v2.3'te neler var**
- Yerleşik DLSS 5 (VODKA'nın neural rendering'i): RTX 50'de NVIDIA'nın imzalı dosyası, RTX 20/30/40'ta openNR 310.9.16 (SHA-256 sabit). RTX 3060'ta 1080p ölçüm: model %50'de DLSS 5 her karede 12 ms.
- Görüntü düzeltmeleri (VODKA 0.8, isteğe bağlı): uzak sokak lambalarının ışığı geri geldi, güneşli zemindeki siyah 16x16 kareler düzeldi.
- XeSS kare üretimi 3x/4x NVIDIA ve AMD'de.
- Disk dolunca shader'lar artık düşmüyor: kaydedilemeyen çeviri o oturumda yine kullanılır.
- Hata raporlarında aynı adresteki tekrar eden istisnalar sayılır, log şişmez.
- Launcher: son 5 oturum ve toplam oynama süresi, güncelleme bildirimi, Sürümler sayfası, DLSS 5 seçim kartı.

**F4 menüsü (Port'ta MENU HUB, launcher'dan açılır; Native'de hep var)**
- Silahlar ve araç spawn
- Uçma modu, ışınlanma
- Ölümsüzlük, aranmama
- Oyunun kendi hile kodları
- Saat, hava ve trafik
- Süper zıplama, hayalet mod ve daha fazlası

## Gereksinimler

- Windows 10/11 64 bit, NVIDIA ekran kartı ve güncel sürücü (AMD ve Intel kartlar için motorda FSR ve XeSS var)
- GTA VI Xbox Series 1.0.2.1 dosyaları
- En az 16 GB RAM. Native için ayrıca yaklaşık 5 GB boş yer. Oyun ve shader önbelleği **SSD'de** olmalı: HDD'de önbellek okuması çok yavaşlar.

## Derleme

```
cargo build --release -p larp
```

`target/release/` altında çıkan motor exe'si, pakette `bin\GTA6.exe` olarak durur. Paket betikleri `paket/` klasöründe. PC (Native) sürümünün kaynağı ve derleme adımları [`native/`](native/) klasöründe.

## Tuşlar

| Tuş | Ne yapar |
|---|---|
| F4 | Menü (MENU HUB) |
| F9 | Performans paneli |
| F10 | Ayarlar |
| Alt+Enter | Tam ekran / pencere |

## Emeği geçenler

- **PC (Native) sürümünün altyapısı:** [Tequila](https://github.com/recompdev/tequila) 0.7.1 (recompdev); üstüne geldiği projeler [native/ATTRIBUTION.md](native/ATTRIBUTION.md) içinde.
- **[SHADDER](https://github.com/shadder6/SHADDER)** (shadder6): Xbox portunun temeli.
- **[larp / LarpCity](https://github.com/larpcity/larp)** ve katkıcıları: motorun temeli.
- **Coroq** (GPL-3.0-or-later): `shaders/replace/by-hand/` altındaki elle yazılmış hesap programları.
- **Whiskey** (VODKA üzerinden): güneş gölgesi programlarının hızlı hâli.
- **[Clancy](https://github.com/ka1qux/clancy-larp)**, **[VIctory Suspect](https://github.com/DKSus17/Suspect)**, **[larp-more-better](https://github.com/larp-more-better/larp-more-better)**: çökme korumaları, Intel ve AMD düzeltmeleri, belirme mesafesinin tutulması.
- **[VODKA](https://github.com/skuza-oss/vodka)**, **VIctory**, **CptnTrainer**, **Z-ROX**, **mandy** (ProjectLeonida), **scripthook-vi** native veritabanı: menü özellikleri ve düzeltmeler. Alındıkları yer kaynak kodda yazılı.
- **[ViceHook](https://github.com/0x000NULL/vicehook)** ve **[vicerpf](https://github.com/0x000NULL/vicerpf)** (Ethan Aldrich, MIT): kahraman modunun yükleyicileri ve modelini hazırlayan araç.
- **LarpSandwich Native** (MochaMishu) ve **Tequila v1.0.0**: yumuşak geliş ve akıcı yükleme.
- Üçüncü taraf kütüphaneler: [CREDITS.md](CREDITS.md).

## Lisans

GPL-3.0-or-later ([LICENSE](LICENSE)).

---

## English

**PANDİK** runs the Xbox Series (GDK, "Scarlett") build 1.0.2.1 of GTA VI on Windows from your own dump, in two ways: a compatibility layer of the open-source larp lineage (the **Xbox port**), and since v3.0 a **PC (Native) version** that turns the player's own executable and shaders into a Windows program on the player's PC, on Tequila's native base (see the credits above). It ships no game data and no title executable.

### How it works

| Part | Crate | What it does |
|---|---|---|
| PE loader | `larp-pe`, `larp-loader` | Loads the title's PE32+ image, applies relocations, TLS and resolves imports (IAT) against our HLE modules |
| HLE runtime | `larp-hle` | Re-implements the GDK system libraries: `xgameruntime`, `kernelx`, `xmem`, XGameSave, GameInput, XStore, DirectStorage and audio (XMA2) |
| Graphics | `larp-gpu` | Translates `d3d12_xs` (the Xbox D3D12 variant) to PC D3D12: command lists, descriptor heaps, texture tiling and swizzle, BCPack |
| Shaders | `larp-shader`, `larp-pipeline` | RDNA2 shader recompiler to DXIL, with a pipeline cache on disk |
| Formats | `larp-formats`, `larp-deflate`, `larp-opus` | RPF9 and game file formats, compression, audio |
| Upscaling | `larp-gpu` | DLSS, FSR 3.1 and XeSS upscaling and frame generation, ultrawide (`larp-ultrawide`) |

### What PANDİK adds

- **PC (Native) version (v3.0):** a second launcher (`PANDIK Launcher Native.bat`) beside the port's. The Windows program, the shader pack and the pipelines are made from the player's files and stay on the PC (about 5 GB). Settings and shaders are apart from the port's; saves are shared, the newest wins, and what is replaced is backed up.
- **One glass look for both (v3.0):** F4 trainer, F9 figures and F10 settings drawn by the same code in both engines, Turkish and English, with mouse, keyboard and pad.
- **Graphics levels (v3.0):** five levels and the player's own, in F10 and in both launchers. A level is asked for before it is taken: how many settings change, and whether the card has the memory it needs.
- **Shaders made ready from the launcher (v3.0):** `shaders --prepare` in both engines makes what is missing without starting the game, with progress and time left.
- **A page "Mods" and our own hero (v3.4, both launchers, off until switched on):** "Kahraman E" is an original character with flight, an eye beam, freezing breath, super speed, and grabbing and throwing people; the cape is a cloth simulation of 13x16 points written into the game's skinning table. The package holds no game data for it: what was shaped from the game's own body is stored only as distances from it, and the model is put together on the player's PC from the player's own files (28 to 32 s here, 1 GB on disk, the game folder is only read). Sources in [kahraman/](kahraman/README.md).
- **Textures kept by the card's memory (v3.4, native):** they lie on the card alone in this engine, but the rule went by the PC's free RAM and held them back in nearly every frame on a 16 GB PC. Textures around the camera now reach 200 m. In both engines what is in view gives way last at speed.
- **The driver's shader cache stays on (v3.4, native):** where Windows is in developer mode it was switched off and every pipeline was compiled anew in every run, 68 ms each instead of 3.5.
- **Pipelines read ahead of their first draw (v3.4, native, `LARP_PIPELINES_NEAR`):** 147 first draws that read from a hard disk took 10.9 s together, and 0.5 s with the same data in memory.
- **No reader waits for a disk that stands still (v3.4, both engines, `quick_reads`):** a read of a kept texture is given up after 25 ms and comes from the game's own file; neighbouring pieces of up to 512 KB are one read.
- **Soft arrival (v3.4, `soft_arrival`) and smooth loading (native):** houses, props, trees and finer textures that finish loading in view come in over about 0.3 s. It hides the jump and loads nothing sooner. Part of the native presets on PCs with room, off in the port.
- **Fine textures before they are in view (v3.3, both engines, `textures_around`, opt-in):** the title asks for an object's fine textures only while the object is in view, so trees and buildings changed from coarse to fine as the camera turned to them. The title's own world search now finds what stands within 120 m of the camera, whichever way it looks, and the title's own functions ask for its textures. The distance shrinks while the card, the RAM or the disk have little to spare. Not played yet.
- **Shade under cars with an upscaler (v3.3, both engines, `light_probes`, opt-in):** the title measures indirect light once per 32x32 square of the drawn picture, so at half the width there are a quarter of the squares and the shade under a car swarms. The squares are 16x16 while an upscaler draws at about 0.67 of the width or less, up to the number the title makes itself for 3840x2160. Worked out at 1.5 to 4 ms a frame on an RTX 3060; nothing changes at full size. Not played yet.
- **Camera cuts in frame generation (v3.3, both engines, on):** cuts the title does not report, and long stalls, are found from the camera itself, so no picture is generated between two different scenes. `LARP_FG_CUTS=0` turns it off.
- **Moving shadows in FSR frame generation (v3.3, native, opt-in):** the motion of a shadow on the ground is found from two frames and given to the generator. In our test scene the error under a moving car fell from 21.9 to 4.1 (of 255) near the camera. DLSS finds shadow motion itself and one of its scenes got worse with it, so it is for FSR only.
- **Presets worked out for the PC (v3.3, native launcher):** Recommended, Best picture, Smoothest and Lowest latency, from the card, its memory, the CPU, RAM, disk and the player's last sessions, each with the frame rate it expects. Checked against measurements on one PC (RTX 3060); worked out for the others.
- **The port's mods in the native version (v3.2):** `.dll` and `.asi` files in `bin\mods` are loaded by both. The game answers to its console name (`larp-image-<build>.dll`) for modules of the mods folder, and its headers in memory say the console version's image size; without the second, mods that check their build by it loaded and then stayed off. Mods load last, after the engine's own patches, and `LARP_MODS_CHECK=1` loads them, lists the places they changed and ends without playing. With 13 mods on the test PC: 10 places hooked instead of 1, none shared with ours. Not played yet.
- **A page for mods in both launchers (v3.2):** single mods or all of them on and off, a check without entering the game, and a way out when a mod keeps the native version from starting.
- **Hitches that come like a clock (v3.2, port):** after nine evenly spaced long frames the engine reads every thread's stack in the next six of them and logs which modules ran inside the title's threads; the launcher's log analysis names the mod.
- **Late textures and pop-in (v3.1, both engines, four opt-in switches):** the causes are in the title's own streaming rules. It drops a texture half a second after it was last in view, room or not (`texture_keep`: 15 s while the pool, the card and the RAM have room); it picks texture detail for the drawn picture and not for the upscaled one (`finer_textures`); above 100 km/h it stops refining small things (`drive_textures`); and the thread that puts trees, car parts and buildings into the world runs at the lowest rank and starves on six cores (`world_loader`).
- **Ground drawn again (v3.1; built in natively, with `fast_textures` in the port):** the title renders the ground into its own tile cache once and does not repeat it when finer textures arrive. Tiles are drawn again then, and the cache is larger.
- **Memory given back in play (v3.1, native, with one of the texture switches):** the driver's mapped shader files leave the working set when less than 2 GiB has been free for 20 s. Before, they left only after a minute without driver compile work, which does not come while playing.
- **Frame generation latency (v3.1):** with XeSS the wait now sits before the game tick reads the pads, not behind the present. Natively the tick is held without NVIDIA's driver too, DLSS generation falls back to FSR where it cannot run, and Frame Warp (experimental, off) turns every shown picture to the newest view.
- **Native launcher fixes (v3.1):** the chosen output resolution reaches the engine (v3.0 always put out 4K), and DLSS INT8 generates frames without the MFG Unlocker.
- **More of the port in the native version (v3.1):** direct file reads, a working set floor, a card memory reservation, Discord, the Turkish patch, achievements, play sessions, detailed logs, and in F4 31 more rows, 645 places, player models and the title's own cheats.
- **Title guards (v3.1, on):** ten more places where the title's code ends the game, each checked byte by byte before it is patched.
- **Finer textures sooner (v3.0; `fast_textures` in the port, opt-in; built in natively):** the title asks for 5 finer texture levels a frame, a number made for 30 frames a second. The cap now follows the frame time and the card's free memory (up to four times the console's pace, the title's own when memory is short). In the port real-time reads also keep the title's order, two below-normal readers help while reads pile up, and uploads past 48 MB a frame wait for the next one, whole textures at a time.
- **The distance objects appear at (v3.0):** the port's title writes 1 over its world detail scale, so `lod_scale` and `draw_scale` moved nothing but grass. It is held now, once a frame.
- **Native fixes (v3.0):** each change of the ray-tracing quality lost 250 to 700 MB of address space and a few in a row ended the game; the memory page the two native programs share had two layouts, so every start looked at all pipelines again (15 to 20 s here).
- **Port guards (v3.0):** three places where the title ends for certain answer "nothing", console instructions an Intel processor lacks are replaced where they first fault, two AMD translation forms, a card memory floor on 3 to 12 GB cards.
- **F4 menu (MENU HUB):** an in-game menu that calls the game's own script natives: weapons, vehicle spawn, fly mode, teleport, god mode, wanted level, time, weather and traffic.
- **PANDIK launcher:** one window for every engine setting, read from the engine itself (`GTA6.exe schema`), with VRAM-based tiers (6 GB / 8-12 GB / 16 GB+), presets, an FPS estimate, a game-files check and one-click log collection.
- **Settings chosen for the PC (v2.6):** on a new install the launcher looks at the card, RAM, CPU and disks once and sets output size, upscaler mode, console profile, frame generation and the memory options. An existing `options.ini` is left as it is; the same choice is one click away as a preset.
- **Fewer hitches on PCs short of RAM (v2.6):** the NVIDIA driver's shader cache and three large guest memory blocks (2.3 GB) kept on an SSD instead of a hard disk, the driver's bind data for preloaded pipelines kept resident, streaming targets not read back before they are overwritten, and only the pipelines of the last three runs preloaded. Same 81 s route on a 16 GB PC with the page file on a hard disk: frames of 150 ms or more took 32.7 s before and 4.0 to 10.9 s with all five on (three runs).
- **Files read past the file cache (v2.6.1, `direct_reads`):** DirectStorage reads and the decoded-texture store use `FILE_FLAG_NO_BUFFERING`, so streaming at 60 to 100 MB/s no longer pushes the title's own memory out of a full RAM. Files on a hard disk are still read through the cache. Same route on a 16 GB PC, frames of 150 ms or more after the world opened: 8 (3.61 s, longest 1197 ms) before, 3 (0.48 s, longest 168 ms), 1 (0.16 s) and none in three runs with it. The one long frame while the world loads is still there.
- **Cheaper sun shadows (v2.7, always on):** the two checkerboard sun-shadow programs run on paired lanes, with one group barrier a pass for 144. Port Gellhorn 6.2 to 1.9 ms on an RTX 3060, the starting house 4.5 to 1.5 ms, Mount Kalaga 3.8 to 1.2 ms. From Whiskey, by way of VODKA 0.9.2.
- **Hand-written compute programs (v2.7, `hand_shaders`, opt-in):** eight of the title's programs (fog, indirect light, reflections) as the Coroq project wrote them by hand. The eight take 4.5 ms a frame instead of 5.6 to 7.4; the card's whole work goes down by up to 1 ms, because the programs overlap. No frame rate change was measured.
- **Texture copies without a wait (v2.7, `free_copies`, opt-in):** copies into textures no shader has seen yet do not wait for the compute queue. While driving the card stood idle 5.3 ms a frame instead of 7.9.
- **Shader cache kept across the update (v2.7):** the translation cache keeps the identity of v2.6.1, except for the programs this version changed.
- **F4 weathers (v2.7):** the menu offers the title's own weather names; five of the nine it offered before did not exist in this build.
- **Optional performance settings,** each with its own switch: DirectStorage inflate cache, recording thread count, DLSS preset K/M.
- **Built-in DLSS 5 (neural rendering, NGX Feature 18)** ported from VODKA: no MFG Unlocker or ReShade needed. RTX 50 uses NVIDIA's signed `nvngx_dlssnr.dll` through NGX (Authenticode signer checked); RTX 20/30/40 use the hash-pinned openNR 310.9.16 runtime through a direct route (driver 610.88+). The model can run at 100/75/50/25% of the output size.
- **Shader recompiler fixes** (opt-in, per-program rules keyed by BLAKE3 hash, so only those programs are translated again): far streetlamp profiles sampled as cube arrays in the DXIL (`TextureCubeArray`, face + 8 x slice), point samples of the sun shadow min/max pyramid nudged as the RDNA2 sampler rounds (black 16x16 tiles on NVIDIA), sun tile flags packed whole.
- **XeSS frame generation 3x/4x** on NVIDIA and AMD, with frame pacing.
- **Self-updating launcher:** checks the GitHub releases of this repository at start, installs a release zip after checking its size and SHA-256 digest, backs up replaced files and keeps the player's settings, controls and saves; a Versions page switches to any release.
- **Log analysis in the launcher:** reads the last game's log (world time, FPS, compile stalls, hitches, free RAM at the pipeline preload, frame generator, DLSS 5 GPU time, VRAM pressure, cache disk errors) and offers the setting that fixes each finding, applied only after the player confirms.
- **Preload under low RAM (opt-in):** the pipelines earlier runs drew are preloaded with only the commit floor, not the 2 GB free-RAM floor; with 946 MB free at start this turned 229 in-world compile stalls into 0.
- **Console picture presets (v2.5):** Series S (1280x720 to 1920x1080), Series X and PS5 (2560x1440 to 3840x2160) and PS5 Pro (the same with ray-traced shadows). Every graphics value is the title's own for that console. The game files are the Xbox build, so the PS5 presets use the Series X values.
- **Console texture budget (v2.5, opt-in, cards of 10 GB and more):** streamed textures keep the console's own budget (Series X 1,855 MB, Series S 1,029 MB) while the VRAM tier lowers the rest; the 8-12 GB tier gave them 952 MB before.
- **Paged-out memory read back in small reads (v2.5, opt-in):** 64 pages at most and one second of disk time a pass. v2.4 queued a whole chunk at once and could cause freezes on a hard disk. Pages read back go into the working set while 1.5 GB of RAM is free.
- **Measuring tools (v2.5, opt-in):** GPU time per frame by program, and every thread's stack while a frame is late.
- **Mouse in both in-game menus (F10 settings, F4 menu):** the overlay keeps the layout it drew (tabs, rows, value arrows, scroll bar) and hit-tests the cursor against it, so wheel, click, drag and right click work; presses made in a menu never reach the title.
- **Offline achievements (opt-in):** the title's libHttpClient calls to the achievements service are observed and its unlock reports kept locally; the launcher matches them to the 55 trophies.
- **Memory work (opt-in):** equal D3D12 pipeline state objects share one driver object, stored shader containers are read from a memory-mapped cache file, upload heaps come in smaller blocks: main menu 6,629 MB to 5,571 MB, private commit in the world 18.6 GB to 17.8 GB. Memory of the game that Windows paged out can be read back in the background while RAM is free.
- **Crash and hang guards from SHADDER v11.5 (opt-in):** GPU record pools, the vehicle pool's free list, deleted child entities, record-set wraparound and stranded job workers; each site is byte-verified before it is patched.
- **Two picture fixes from VODKA 0.9 (opt-in):** a D3D12 enhanced barrier from the distant window culling dispatch to its `ExecuteIndirect` draws (windows white or flashing at night), and the hair resolve's colour tables snapshotted when the copy is recorded (hair flashing grey). Both apply only to the programs they name by BLAKE3 hash.
- **NVIDIA Image Scaling (NIS)** as a third sharpener, SDR and HDR.
- **Detailed logs (opt-in):** one file per subject while the game runs, and a report that lines every hitch over 150 ms up with what the PC did in that second.
- A full disk no longer drops shaders: a translation the cache cannot store is still used for the run.
- A blue overlay theme and logo.

### Status

| Area | Status |
|---|---|
| GTA VI executable loads and boots | ✅ |
| Intro, loading screen and main menu | ✅ |
| Story mode: the open world loads and is drawn | ✅ |
| Playable on foot and driving, keyboard/mouse and controller | ✅ |
| Shader pipelines | ✅ First start compiles about 60,000 pipelines (20-30 min), later starts load them from the cache |
| PC (Native) version | ✅ Played on an RTX 3060, see below. Not tried on AMD or Intel cards, nor on 8 GB cards |
| Hero mod (v3.4) | 🟡 Changing, flight and the other powers were played on the native version. The cape's cloth, the new grab and throw and the new eye beam are not played yet. In the port only the loader was checked, not played |
| Textures around the camera, shade under cars (v3.3) | 🟡 Played on the native version, see below. Not yet played in the port |
| Texture and pop-in switches (v3.1) | 🟡 One 14 min drive on the native version, see below. Not yet played in the port |
| Frame Warp for every shown picture (v3.1) | 🟡 Experimental, off by default: a GPU hang was seen once with it at 4K and full card memory, cause not found |
| Built-in DLSS 5 (neural rendering) | ✅ Evaluated in game on RTX 3060 (openNR route) |
| XeSS frame generation 3x | ✅ |
| Long session stability | ✅ 4 h 10 min in the open world without a crash (one session, RTX 3060) |
| Performance | 🟡 See the measurements below |
| Full story completion | ✅ Finished, as reported by the maintainer. The build it was finished on is not noted yet |

### Playtest and measurements

Session of 2027-01-01, the PC (Native) engine of v3.4, byte for byte the one in the package (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM), with the texture switches, soft arrival and smooth loading on and the hero mod loaded:

| | |
|---|---|
| Settings | 2560x1440 output, DLSS Ultra Quality, no frame generation, Series X profile |
| Length | 12.5 min, no crash |
| Frame rate | 19.1 fps median, 15.3 to 24.2 fps for the middle 80% (132 log lines) |
| Hitches | 1 of half a second or more, 568 ms (13 in the 28 min session below) |
| Textures | The maintainer calls late textures "nearly solved". The latest in view came 453 to 757 ms late; 55 to 94% of a wait is the disk |
| Not covered | The port of v3.4, other cards, the hero's new cape, grab and eye beam |

Session of 2026-12-28 in the evening, the PC (Native) version of v3.2 (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM):

| | |
|---|---|
| Settings | 2560x1440 drawn and shown, DLSS at full size, no frame generation, Series X profile |
| Length | 28.3 min, no crash |
| Frame rate | 19.1 fps median, 15.8 to 26 fps for the middle 80% (289 log lines) |
| Hitches | 13 of half a second or more, the longest 2,745 ms |
| Known problem | After loading, 20 of the 32 frames over 200 ms waited for ready shaders from the SSD. That drive answers small reads in 214 ms instead of 0.2 ms for about 3 s now and then, with the game closed too. Not solved in the engine |

Drive of 2026-12-28, the PC (Native) version with v3.1's texture switches on (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM, a browser and Discord open):

| | |
|---|---|
| Settings | 1488x832 render, 2560x1440 output, DLSS Balanced, 2x DLSS frame generation, Series X profile |
| Length | About 14 min: teleports, a little city, motorway at speed. One round, no crash |
| Motorway, 2.6 min | 18.5 fps rendered on average, 15.3 lowest; 36 to 42 fps shown with generated frames |
| Longest wait for a file | 43 to 112 ms for most log lines, 610 ms once entering a town. 1,771 ms in the session before, on another route and without the switches |
| Known problem | In the first six minutes free RAM was 200 to 800 MB and the switches held back; 43 of the 56 hitches over 150 ms fell there |
| Build | v3.1 without the change that gives memory back in play. That change answers the known problem and is covered by unit tests only |

Playtest of 2026-12-27, the PC (Native) version (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM):

| | |
|---|---|
| Settings | 1920x1080 render, 3840x2160 output, DLSS Performance, no frame generation; other settings were changed during the session |
| Length | 18.5 min, ended normally, no crash. The session before it ended in the ray-tracing crash that v3.0 fixes |
| Rendered frame rate | 22.9 fps median, 18.7 to 29.9 fps for the middle 80% (85 log lines, one every 5 to 20 s) |
| Build | The native engine just before v3.0's texture, distance and ray-tracing changes |

Measured on 2026-12-26, the engine source of v2.7 (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM, a browser and Discord open; Series X profile, 2560x1440 render, 3840x2160 output, DLSS Quality, no frame generation):

| | Before | v2.7 |
|---|---|---|
| Frame time, Port Gellhorn, fixed camera | 76.7 ms | 71.3 ms |
| Frame time, Mount Kalaga, fixed camera | 73.8 ms | 71.5 ms |
| Frame time while driving, mean of four runs each, `free_copies` off and on | 76.2 ms | 75.1 ms (within the noise) |
| Card idle while driving, `free_copies` off and on | 7.9 ms a frame | 5.3 ms a frame |
| The eight hand-written programs, `hand_shaders` off and on | 5.6 to 7.4 ms a frame | 4.5 ms a frame |

At the starting house this comes to about 13.8 fps rendered. The pictures were compared at noon, evening, night and morning and in fog and storm, and no difference caused by these changes was seen. Not tested: other cards.

Playtest of 2026-12-25, the engine source of v2.6.1 (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM, a browser and Discord open):

| | |
|---|---|
| Settings | Series X profile, 2560x1440 render, 3840x2160 output, DLSS Quality, no frame generation |
| Length | 9.3 min, 6.5 min of it in the open world, no crash |
| Scene | Nine teleports across all seven regions, running, a short drive of about a minute |
| Rendered frame rate | 13.4 fps median in the world; about 12 fps in the car |
| Hitches of 150 ms or more | One of 258 ms once the world had opened; one frame of 1.25 s while it loaded |
| Compared with the old way of reading, same day and route | 8 hitches, 3.61 s in all, longest 1.2 s. The frame rate is the same: the fix is for freezes |
| Not tested | Long drives at speed, other PCs |

Measured on 2026-12-24 with the settings the launcher picked by itself (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM, a browser and Discord open):

| | |
|---|---|
| Settings | Series X profile, 1707x960 render, 2560x1440 output, DLSS Quality, 2x DLSS frame generation |
| Vice City, on foot | 14 to 20 fps rendered, before generated frames |
| Under trees by the starting house | 14 fps rendered |
| Rendered frame rate | 16.9 fps median, 13.6 to 18.9 fps for the middle 80% |
| Hitches of 150 ms or more | 36 in the first 51 s after the world opened (17 s in all, longest 2.5 s), none in the next 4.5 min with three teleports and running, then two (0.8 and 1.4 s) at the end |
| Length | 5.5 min in the world, no crash |
| Build | The same engine source as v2.6, one session |

RTX 30 frame generation used the DLSS INT8 runtime, which is not in the package; without it the launcher picks FSR frame generation, not measured in this session.

Playtest of 2026-12-23, the Series X preset (RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM):

| | |
|---|---|
| Length | 10.8 min, ended normally, no crash |
| Settings | 2560x1440 render, 3840x2160 output, DLSS Quality, console texture budget, no frame generation |
| Rendered frame rate | 10.7 fps median, 8.1 to 12.6 fps for the middle 80% |
| Known problem | Freezes while driving: 26 frames of 400 ms or more. In 20 of them the hard disk holding the Windows page file was at least 80% busy |
| Build | The engine just before v2.5. v2.6 and v2.6.1 are the answer to these freezes (see above) |

This preset is heavy: a mid-range card such as the RTX 3060 does not reach 30 fps with it. The older session below uses 1080p output.

GTA VI loads from its own executable, boots through the intro to the main menu and loads story mode into the open world. There the player walks and drives with keyboard and mouse or a controller, with the HUD, the map and the pause menu working. The maintainer reports that the whole story has been finished; the build it was finished on is not noted yet.

Playtest of 2026-12-22, one session on an RTX 3060 12 GB, Ryzen 5 5500, 16 GB RAM, Windows 11:

| | |
|---|---|
| Length | 4 h 10 min, 4 h 06 min of it in the open world, ended normally from the game, no crash |
| Settings | 1920x1080 output, DLSS Quality (1280x720 render), XeSS frame generation |
| Rendered frame rate | 22.4 fps median, 19.5 to 26.9 fps for the middle 80% of the session (before generated frames) |
| Scene | 5,500 draws per frame median |
| Build | The engine just before v2.4; menu mouse support and the two VODKA 0.9 picture fixes came after this session and are covered by unit tests only |
| Source | 2,892 frame rate lines, one every 5 seconds, in the engine's own log |

- GTA VI runs in the open world at 20-30 fps native on an RTX 3060 Ti 8 GB with a Ryzen 5 5600X (tester report), and about 50 fps with FSR 2x frame generation.
- Our own run reached the open world with a 3840x2160 output at 11 fps before tuning; the launcher now sets the output resolution from the settings.
- RTX 3060 12 GB, 1080p, DLSS upscaling with XeSS 3x frame generation (v2.3): 54-56 fps shown with no compile stalls in the world; built-in DLSS 5 costs 39 ms per frame at full model size and 12 ms at 50% (44 fps shown).
- Keep the game and the shader cache on an SSD: with the cache on a hard disk, loading 90,000 cached pipelines took far longer than on an SSD.

### Build

```
cargo build --release -p larp
cargo test --workspace
```

Tests: `cargo test -p larp-gpu -p larp-hle -p larp` (1,084 tests passing) and `cargo test -p larp-shader` (186 tests passing, including the per-program shader rules).

The native version has its own workspace and steps: see [`native/README.md`](native/README.md).

The engine executable built under `target/release/` goes in the package as `bin\GTA6.exe`. Package scripts are in `paket/`.

### Legal

No game files, game code or game assets are included. You need your own copy of the game. Not affiliated with the game's developer or publisher. Single-player use only. GPL-3.0-or-later.

---

PANDİK
