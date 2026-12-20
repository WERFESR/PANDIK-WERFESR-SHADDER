# PANDIK launcher: Başarımlar. GTA VI'ın 55 kupası (PlayStation listesi, powerpyx.com GTA VI kupa rehberi, 18.11.2026)
# ve oyunun kendi gönderdiği başarım kayıtları (motor: LARP_ACHIEVEMENTS=1, data\7952987A\basarimlar.txt:
# Xbox başarım numarası, yüzde, unix zamanı). Xbox numarası ile kupa eşleşmesi oyunda doğrulandıkça Xbox
# sütununa yazılır; eşleşmesi bilinmeyen kayıtlar "numara" olarak gösterilir. launcher.ps1 dot-source eder.

# Her satır: Grade (P/G/S/B), Name, Desc (Türkçe), Xbox (oyunun başarım numarası; bilinmiyorsa '').
$script:Trophies = @(
    @{ Grade = 'P'; Name = 'Vice Got a Price!'; Desc = 'Diğer bütün kupaları kazan.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Just Like Paradise'; Desc = 'Gone Fishing görevini bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Paradise Lost'; Desc = '1. bölümü bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'T**s Ass Drug Money'; Desc = '2. bölümü bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Vice City, Baby!'; Desc = '3. bölümü bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Top Of The World, Ma'; Desc = '4. bölümü bitir.'; Xbox = '' }
    @{ Grade = 'G'; Name = 'You Gotta Know When to Get Off'; Desc = 'Son görevi bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Trust'; Desc = 'Breakfast Run görevini bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Break the Bank'; Desc = 'The Cartel Heist soygununu bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Family Matters'; Desc = "Child's Play görevini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'DWNFALL'; Desc = 'Headliners görevini bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Hi-Jacked'; Desc = 'VCIA Takedown görevini bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Snow Storm'; Desc = 'Operation Savage Glory görevini bitir.'; Xbox = '' }
    @{ Grade = 'G'; Name = 'A Long Road'; Desc = 'Oyunu %100 bitir.'; Xbox = '' }
    @{ Grade = 'S'; Name = 'Cunning Stunts'; Desc = '250 akrobasi (stunt) yap.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Master of None'; Desc = 'Her etkinlik türünü bir kez dene.'; Xbox = '' }
    @{ Grade = 'S'; Name = 'The Shootist'; Desc = 'Bütün atış poligonu görevlerinde altın madalya al.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Top Fun'; Desc = 'Her yerde bir Top Fun drone yarışı kazan.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Earn Cash, Not Kudos'; Desc = '20 farklı yarış kazan.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Baited My Tackle'; Desc = "Balık tutma yarışında Cal'i yen."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Stick Fiddler'; Desc = 'Bir atari oyununu bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Road to Rehabilitation'; Desc = "Andy'nin son görevini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'This Was No Boat Accident'; Desc = "Kenton'ın son görevini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'The Lone Rider'; Desc = "Billy'nin son görevini bitir."; Xbox = '' }
    @{ Grade = 'S'; Name = 'Strangers & Freaks'; Desc = "Leonida'daki yabancıların 8 görev dizisini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Supply & Demand'; Desc = "Randy'nin son görevini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Spin On This!'; Desc = "Tyrone'un son görevini bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Positive Mental Attitude'; Desc = "Leonida'daki bütün meditasyon noktalarında meditasyon yap."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Fair Game'; Desc = 'Bret için eşsiz bir hayvan avla.'; Xbox = '' }
    @{ Grade = 'S'; Name = "Don't Touch My Deck"; Desc = '3 koleksiyon kartı setini tamamla.'; Xbox = '' }
    @{ Grade = 'S'; Name = 'You WAiNKer!'; Desc = '100 yerde WAiNK yap.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'One Last Thing'; Desc = '50 meydan okuma (challenge) bitir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Hot Together'; Desc = 'Ortağınla 4 yıldızlı aranmadan kurtul.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Retail Therapy'; Desc = 'Ortağınla aranma seviyesini kaybetmeden art arda 3 dükkan soy.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Whip It Good'; Desc = '100 araç keşfet.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Gunslinger'; Desc = 'Tek bir Combat Focus kullanımında 5 düşman indir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Catch Me If You Can'; Desc = "VCIA'dan plansız bir ayrılış yap."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Challenging Tank'; Desc = "Bu Rhino'ların içi biraz sıcak."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Sneakthief'; Desc = 'Bir kuyumcuyu fark edilmeden soy.'; Xbox = '' }
    @{ Grade = 'S'; Name = 'Maximum Withdrawal'; Desc = '5 banka kasası soy ve kaç.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'A Classic Blitz Play'; Desc = 'Bir zırhlı araç soy ve kaç.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'The Goodtime State'; Desc = "Leonida'nın her yerini keşfet."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Pest Control'; Desc = 'Her çetenin bir yasa dışı işini soy.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'In The Beginning...'; Desc = "Ocean Beach'te manzaraya karşı bir kokteyl iç."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Capital Offense'; Desc = 'Bir araba galerisinden klasik şekilde camı kırarak çık.'; Xbox = '' }
    @{ Grade = 'B'; Name = "Let's Go Bowling"; Desc = "Kolt & Associates'in bowling salonunda işi bitir."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Personal Best'; Desc = 'Herkese hitap eden bir ortaklık.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Actions Speak Louder'; Desc = 'Yapılan seçimler (iyisi de kötüsü de).'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Bad Luck, I Guess'; Desc = 'İkinci seferde olur.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'The Truth Is Out There'; Desc = 'Az önce ne oldu böyle?'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Ten Pin'; Desc = 'Araçtan yakın dövüşle birini devir.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Dime on the Dollar'; Desc = "İşaretli banknotları bağlantıların üzerinden aklayarak 250.000 $ kazan."; Xbox = '' }
    @{ Grade = 'B'; Name = 'Treat Yo Self'; Desc = 'Bütün dükkanlarda toplam 100.000 $ harca.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Little Boxes'; Desc = 'Bütün garaj mülklerini satın al.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'On the Spot'; Desc = "Scooter Bros uygulamasına 10 araç kaydet."; Xbox = '' }
)

# Oyunun gönderdiği kayıtlar: her başarım numarası için en yüksek yüzde ve ilk %100 olduğu zaman.
function Get-AchievementRecords([string]$Root) {
    $path = Join-Path $Root 'data\7952987A\basarimlar.txt'
    $by = @{}
    if (-not (Test-Path -LiteralPath $path)) { return $by }
    foreach ($line in [IO.File]::ReadAllLines($path)) {
        $f = $line -split "`t"
        if ($f.Count -lt 3) { continue }
        $pct = 0; [void][int]::TryParse($f[1], [ref]$pct)
        $t = [long]0; [void][long]::TryParse($f[2], [ref]$t)
        $old = $by[$f[0]]
        if (-not $old) { $by[$f[0]] = [pscustomobject]@{ Id = $f[0]; Percent = $pct; Unlocked = $(if ($pct -ge 100) { $t } else { 0 }) } }
        else {
            if ($pct -gt $old.Percent) { $old.Percent = $pct }
            if ($pct -ge 100 -and -not $old.Unlocked) { $old.Unlocked = $t }
        }
    }
    return $by
}
