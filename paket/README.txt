WERFESR - GTA VI (Xbox Series 1.0.2.1 dosyalariyla, Windows'ta)        made by WERFESR

GEREKENLER
  - GTA VI'nin Xbox Series 1.0.2.1 dosyalari (game_scarlett_master.exe'nin oldugu klasor).
  - NVIDIA ekran karti ve guncel surucu, Windows 10/11 64 bit.
  - Ilk acilista internet (istersen TR yama icin; yoksa oyun yamasiz acilir).

KURULUM (bir kere)
  1. Bu klasoru istedigin yere cikart (ornek: D:\WERFESR-GTA6). Yolunda Turkce harf olmasa iyi olur.
  2. Bu kadar: ilk acilista oyunun klasorunu (game_scarlett_master.exe) kendisi arar, bulur ve
     game-dir.txt'ye yazar; TR yama icin sorar. Bulamazsa configure.cmd'yi ac,
     oyunun klasorunu yaz, Enter.

OYNAMAK
  series-x.cmd   oyunu baslatir (oyun kendini Xbox Series X sanir)
  series-s.cmd   ayni sey, Xbox Series S olarak (zayif ekran kartlarinda bunu dene)
  - TR yama (Turkce altyazi, turkceoyna.com): ilk acilista SORAR (Evet/Hayir penceresi). Evet dersen indirip
    kurar; Hayir dersen bir daha sormaz, indirmez. Kuruluyken her aciliste yeni surum var mi bakar;
    varsa yine sorar (Hayir dersen o surumu bir daha sormaz, daha yenisi cikarsa sorar).
    Internet yoksa oyun klasorundeki turkceoyna winmm.dll'i kullanir.
  - TR-YAMA-KALDIR.bat  yamayi siler (oyun kapaliyken); sonraki acilista tekrar sorar.
    TR-YAMA-KUR.bat     Hayir demistiysen fikrini degistirir: sonraki acilista kurar.
  - Dil: oyunda F10 > Dil. Turkce secenegi sadece TR yama kuruluysa cikar; baska dil secersen yama
    otomatik kapanir (winmm.dll.kapali), Turkce'ye donunce acilir.
  - ILK ACILIS UZUN SURER: oyunun shader'lari bu bilgisayar icin hazirlanir (cache klasoru).
    Sonraki acilislar hizlidir.

BASLATICI (PANDIK)
  PANDIK-LAUNCHER.cmd (ya da WERFESR-LAUNCHER.cmd, ayni sey) baslaticiyi acar. Solda: Oyna, PC kurulumu,
  Ayarlar, Calisma dosyalari, Konsol. Alttaki Oyna dugmesi Oyna sayfasinda secili Series S / X ile baslatir.
  - Calisma dosyalari > MFG Unlocker (github.com/dashdogy/MFG-Unlocker): DLSS kare uretimini RTX 30/20
    kartlarda da acar (2x-4x). Pakette gelmez; "Indir" GitHub'daki resmi surumu indirir, SHA-256 imzasini
    kontrol eder ve bin\mfg icine koyar; yeni surum cikinca baslatici kendisi gunceller. Anahtarla acilir,
    kapanir (options.ini mfg_unlocker). Oyunda Backspace kendi menusunu acar. NVIDIA Streamline
    (bin\streamline) pakette gelir.
  - Calisma dosyalari > DLSS 5: MFG Unlocker menusune DLSS 5 sekmesini ekler. Pakette gelmez: kendi
    nvngx_dlssnr.dll'ini "Bilgisayarda bul" ya da "Dosya sec..." ile kopyalarsin. Ekran kartini cok yorar.
  - bin klasorune elle version.dll / dxgi.dll olarak konmus bir MFG Unlocker varsa PC kurulumu uyarir;
    "Kenara al" adini .mfg-eski yapar (silinmez).

OYUNDA TUSLAR
  F4         WERFESR MENU HUB: arac spawn ve tamir, Silahlar (oyundaki her silah, mermisiyle), olumsuzluk,
             aranma, gorunmezlik, sinirsiz mermi,
             dayaniklilik, yavas cekim, Jason <-> Lucia, yakindaki kisiye donusme (kaydedilebilir),
             oyunun kendi hileleri (para, silah, arac), saat, hava, waypoint ve sehirlere isinlanma.
  F9         performans paneli (fps, bellek)
  F10        ayarlar (DLSS/FSR, kare uretimi, Reflex ...)
             F10 > Kontroller: klavye/mouse tuslarini istedigin gibi ata (launcher'in Kontroller sekmesi de ayni)
  Alt+Enter  pencere <-> tam ekran

  Mouse ve klavye acik gelir (options.ini: mouse_keyboard = 1):
  mouse kamera, sol tik ates, sag tik nisan, WASD yuru (arabada W/S gaz/fren), Shift kos, Space zipla,
  F araca bin, R sarjor, Q siper, Ctrl egil, Tab (basili) silah carki, V kamera, Esc duraklat.

AYARLAR: options.ini
  (Pakette options.varsayilan.ini gelir; options.ini ilk acilista ondan olusur. Yeni surumu eski klasorun
  ustune acinca senin options.ini'n oldugu gibi kalir.)
  frame_rate, stream_budget (dolan ekran karti bellegi icin), mouse_keyboard, mouse_sensitivity,
  mouse_invert_y, tr_patch_update, werfesr_menu, cache_dir, fullscreen, button_prompts (oyundaki tus
  resimleri: auto / keys = klavye / xbox / playstation; launcher'da Paket ayarlari > Tus resimleri).

ACILIS HIZI
  Her acilista oyunun ~95.000 cizim ayari onbellekten yuklenir (Compiling pipelines). Onbellek
  HDD'deyse bu uzun surer: options.ini'de cache_dir ile SSD'ye al (once cache klasorunu oraya
  kopyala), ornek: cache_dir = C:\WERFESR-cache

BASLATICI (WERFESR-LAUNCHER.cmd)
  Cift tikla: Vice City temali pencere acilir (ek program gerekmez, Windows PowerShell yeter).
  Ana Sayfa    Series X / Series S ile oyunu baslat, TR yama durumu (kur/kaldir), sistem ozeti,
               hazir ayarlar (En yuksek FPS, Dengeli, Goruntu kalitesi, Zayif bilgisayar) ve
               bilgisayarina gore oneri. Bir hazir ayara tiklayinca ne degisecegi listelenir, onaylarsan
               uygulanir.
  Grafik / Gelismis   oyundaki F10 menusunun ayni dosyasi (data\7952987A\settings.ini): F10'daki 104 ayarin
               hepsi, Turkce aciklamayla. 'Menu dili' (language) menulerin dili, 'Oyun dili' (game_language)
               oyunun kendi dili; Turkce sadece TR yama kuruluyken secilir.
  Kontroller   paketin kokundeki controls.ini (oyundaki F10 > Kontroller): 24 kontrol icin "Ata" deyip tusa ya da
               fare dugmesine bas (+ Ekle, Temizle = none, Varsayilan; yuru, korna, radyo, far dahil); fare hassasiyeti, ters fare, tekerlek,
               klavye ile surus ve arac direksiyonu ortalama ayarlari. Eski data\7952987A\controls.ini kullanilmaz.
  Paket ayarlari   options.ini: kare hizi, pencereli tam ekran (fullscreen=1: cercevesiz tam ekran
               pencere, 0: normal pencere; oyunda Alt+Enter gecis, Alt basili = fare serbest),
               mouse/klavye, hassasiyet, cache klasoru, stream_budget.
  Sistem       ekran karti/VRAM, islemci, RAM, sayfa dosyasi, oyun ve cache diskinin SSD/HDD durumu.
  Degisiklikler KAYDET'e (ya da Ctrl+S) basinca yazilir; dosyalardaki yorumlar korunur. Oyun aciksa
  ayarlar bir sonraki acilista gecerli olur. Not: TR yama bu portta dunya yuklemeyi yavaslatir.

SORUN OLURSA
  logs\play.log dosyasini gonder. Kayitlar ve ayarlar data\ klasorunde.
  Guncellerken: yeni paketi yeni klasore cikart, eskisinden data\, cache\ ve game-dir.txt'yi tasi.

LISANS VE KAYNAK
  GPL-3.0-or-later (LICENSE.txt). Kaynak kodu: kaynak\werfesr-larp-kaynak.zip.
  Temeli larp (Marvisak/VIctory catali). WERFESR MENU HUB'in oyun eylemleri ProjectLeonida/mandy ve
  CptnTrainer'dan (GPL-3.0), native listesi modpapi/scripthook-vi'den (CC BY 4.0), tus resimleri
  VIctory'den. TR yama turkceoyna.com'un, bu pakette yok: Evet dersen onlarin sitesinden indirilir.
  Pakette oyun dosyasi yoktur; oyunun kendisi sende olmali.
