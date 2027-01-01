PANDİK 3.4 - GTA VI, Xbox Series 1.0.2.1 dosyalarıyla Windows'ta
==================================================================

GEREKENLER
  - GTA VI'nın Xbox Series 1.0.2.1 dosyaları (game_scarlett_master.exe'nin olduğu klasör). Pakette oyun dosyası yoktur.
  - Windows 10/11 64 bit, güncel sürücülü ekran kartı. NVIDIA RTX kartlarda oynandı; AMD ve Intel kartlarda bizde denenmedi.
  - En az 16 GB RAM. Paketi SSD'ye çıkarın.
  - Native için ayrıca yaklaşık 5 GB boş yer.

İKİ SÜRÜM, İKİ BAŞLATICI
  "PANDIK Launcher Native.bat"   Oyunun PC'ye çevrilmiş hâli. PC programını ve shader paketini ilk açılışta SENİN oyun
             dosyalarından, senin bilgisayarında yapar; bu bir kere olur ve yarım saat ya da daha uzun sürebilir.
             Ayarları options-native.ini ve data-native, shader'ları cache-native, günlükleri logs\native klasöründedir.
  "PANDIK Launcher Port.bat"     Xbox sürümünü uyumluluk motoruyla çalıştırır (PANDIK-LAUNCHER.cmd ile aynı şey).
             Ayarları options.ini ve data, günlükleri logs klasöründedir.
  Oyun kayıtları ikisinde ortaktır: hangisini açarsan aç, önce en yeni kayıt ikisine de konur. Yerinden kalkan kayıt silinmez,
  data\kayit-yedek içinde durur. İstemezsen: Native launcher > Oyna > Oyun kayıtları.

KURULUM (bir kere)
  1. Zip'i SSD'de bir klasöre çıkar (örnek: D:\PANDIK). Yolunda Türkçe harf olmasa iyi olur.
  2. İstediğin başlatıcıyı aç. Oyunun klasörünü kendisi arar; bulamazsa configure.cmd'yi aç ve game_scarlett_master.exe'yi seç.
  3. Oyna sayfasında "Shader'ları hazırla"ya bas. Eksik shader'ları oyunu açmadan derler, kalan süreyi gösterir.
  4. Oyna.
  Shader'lar hazırken basarsan sorar, sonra hepsini baştan yapar. Hazırlamadan oynarsan oyun onları ilk açılışta kendisi derler.

GÖRÜNTÜ SEVİYELERİ
  Launcher > Ayarlar > Grafik'te ve oyunda F10 > Grafik'te: Çok düşük, Düşük, Orta, Yüksek, Çok yüksek, Özel.
  Uygulamadan önce sorar. Kendi ayarların saklanır; Özel'e basınca geri gelir.
  Obje ve ağaçlar gözünün önünde beliriyorsa: "Objelerin belirme mesafesi" 1.25 ya da 1.5 (FPS'i biraz düşürür).
  Sürerken yollar, ağaçlar geç netleşiyorsa ya da araba parçaları sonradan geliyorsa (kapalı gelir, 10 GB ve üstü kartlar için):
  Native'de Dokular ve sahne, Port'ta Paket ayarları: "Dokuları elde tut", "Dokuları ekrandaki boyuta göre yükle",
  "Hızlı sürerken de netleştir", "Sahnedeki şeyler geç gelmesin". Port'ta "Dokular daha çabuk netleşsin" de.
  Kamerayı çevirince ağaçlar, binalar gözünün önünde netleşiyorsa: "Çevreyi önceden netleştir". Kalite, dengeli ya da performans
  kipinde arabanın altındaki gölge karıncalanıyorsa: "Araba altı gölgesi karıncalanmasın". İkisi de kapalı gelir, aynı yerdedir.
  Native > Oyna > "Bu bilgisayara göre": bilgisayarına bakıp dört hazır ayar önerir, tahmini FPS'iyle. Tıklayınca önce sorar.
  Yeni kurulumda Port başlatıcısı bilgisayarı bir kez inceler ve ayarları kendisi seçer; eski options.ini'ye dokunmaz.

OYUNDA TUŞLAR
  F4         menü: araç, silah, ölümsüzlük, aranma, ışınlanma, saat, hava, karakter ve oyunun kendi hileleri
             (Port'ta Paket ayarları'ndan açılıp kapanır)
  F9         performans göstergesi
  F10        ayarlar (tuş atama da burada)
  Alt+Enter  pencere <-> tam ekran
  Menülerde fare: tekerlek kaydırır, tık seçer, < ve > değeri değiştirir, sağ tık geri döner.
  Klavye ve fare açık gelir: WASD yürü, sol tık ateş, sağ tık nişan, Shift koş, Space zıpla, F araca bin, R şarjör, Q siper,
  Ctrl eğil, Tab silah çarkı, V kamera, Esc duraklat. Hepsi başlatıcının Kontroller sekmesinden değişir.

MODLAR
  Mods sayfası: PANDİK'in kendi modları. Şimdilik tek mod var: Kahraman E. Kapalı gelir, anahtarı çevirince açılır, oyunda N ile dönüşürsün.
  Modeli ilk açışta senin oyunundan hazırlanır (yarım dakika ile birkaç dakika; 2,5 GB boş yer ister, 1 GB kaplar). Oyun klasörüne yazmaz.
  Native'de oynandı, Port'ta denenmedi. Kaldırmak için kapat, sonra "Hazırlananı sil".
  Mod dosyaları sayfası: kendi koyduğun modlar.
  .dll ve .asi modları yanlarındaki dosyalarla bin\mods klasörüne koy: Port da Native de oradan kendisi yükler.
  Başlatıcının Mod dosyaları sayfasından tek tek ya da hepsini birden aç, kapat. Kapatılan mod bin\mods\disabled içine taşınır, silinmez.
  Native'de "Modları kontrol et" modları oyuna girmeden dener. Modlar Port için yazıldığından Native'de her biri çalışmayabilir.
  Oyun takılıyor ya da çöküyorsa önce modsuz dene: aynı sayfada "Modları yükle"yi kapat.

EKLER (pakette gelmez, istersen Port başlatıcısı > Çalışma dosyaları'ndan indirilir)
  MFG Unlocker (dashdogy/MFG-Unlocker): DLSS kare üretimini RTX 20/30 kartlarda da açar. Resmî sürüm indirilir, SHA-256'sı denetlenir.
  DLSS INT8 çekirdekleri ve DLSS 5 dosyası. MFG Unlocker ve DLSS INT8'i indirince Native de kullanır.
  TR yama (turkceoyna.com): Port ilk açılışta sorar. TR-YAMA-KALDIR.bat siler, TR-YAMA-KUR.bat yeniden sordurur.

GÜNCELLEME
  Başlatıcı açılışta GitHub'da yeni sürüm var mı bakar, varsa sorar. Zip'in SHA-256'sı denetlenir, değişen dosyaların yedeği
  guncelleme\ klasörüne alınır. Ayarlar, tuşlar, kayıtlar, shader'lar ve modlar korunur.
  Eski sürüme dönmek için: Sürümler sayfası ya da SURUM-DEGISTIR.cmd.

SORUN OLURSA
  Başlatıcının Konsol (Native'de Günlük) sayfasında "Logları topla"ya bas, çıkan zip'i GitHub'da Issues altına ekle.
  Port'un günlüğü logs\play.log, Native'inki logs\native\tequila-native.log.

LİSANS VE KAYNAK
  GPL-3.0-or-later (LICENSE.txt). Kaynak kodu: kaynak\pandik-kaynak.zip ve github.com/WERFESR/PANDIK-WERFESR-SHADDER.
  Emeği geçenler: CREDITS.md ve kaynaktaki native\ATTRIBUTION.md. Kütüphanelerin lisansları: bin-native\licenses.
