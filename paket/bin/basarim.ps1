# PANDIK launcher: Başarımlar. GTA VI'ın 55 kupası (PlayStation listesi, powerpyx.com GTA VI kupa rehberi, 18.11.2026)
# ve oyunun kendi gönderdiği başarım kayıtları. Oyunun başarım numarası N = listede platinden sonraki N'inci kupa
# (20.12.2026 kaydıyla doğrulandı: 1 Gone Fishing %100, 13 %100 tamamlama %9, 34 100 araç %49, 31 50 meydan okuma %10) (motor: LARP_ACHIEVEMENTS=1, data\7952987A\basarimlar.txt:
# Xbox başarım numarası, yüzde, unix zamanı). Xbox numarası ile kupa eşleşmesi oyunda doğrulandıkça Xbox
# sütununa yazılır; eşleşmesi bilinmeyen kayıtlar "numara" olarak gösterilir. launcher.ps1 dot-source eder.

# Her satır: Grade (P/G/S/B), Name, Desc (Türkçe), Xbox (oyunun başarım numarası; bilinmiyorsa '').
$script:Trophies = @(
    @{ Grade = 'P'; Name = 'Vice Got a Price!'; Desc = 'Diğer bütün kupaları kazan.'; Xbox = '' }
    @{ Grade = 'B'; Name = 'Just Like Paradise'; Desc = 'Gone Fishing görevini bitir.'; Xbox = '1' }
    @{ Grade = 'B'; Name = 'Paradise Lost'; Desc = '1. bölümü bitir.'; Xbox = '2' }
    @{ Grade = 'B'; Name = 'T**s Ass Drug Money'; Desc = '2. bölümü bitir.'; Xbox = '3' }
    @{ Grade = 'B'; Name = 'Vice City, Baby!'; Desc = '3. bölümü bitir.'; Xbox = '4' }
    @{ Grade = 'B'; Name = 'Top Of The World, Ma'; Desc = '4. bölümü bitir.'; Xbox = '5' }
    @{ Grade = 'G'; Name = 'You Gotta Know When to Get Off'; Desc = 'Son görevi bitir.'; Xbox = '6' }
    @{ Grade = 'B'; Name = 'Trust'; Desc = 'Breakfast Run görevini bitir.'; Xbox = '7' }
    @{ Grade = 'B'; Name = 'Break the Bank'; Desc = 'The Cartel Heist soygununu bitir.'; Xbox = '8' }
    @{ Grade = 'B'; Name = 'Family Matters'; Desc = "Child's Play görevini bitir."; Xbox = '9' }
    @{ Grade = 'B'; Name = 'DWNFALL'; Desc = 'Headliners görevini bitir.'; Xbox = '10' }
    @{ Grade = 'B'; Name = 'Hi-Jacked'; Desc = 'VCIA Takedown görevini bitir.'; Xbox = '11' }
    @{ Grade = 'B'; Name = 'Snow Storm'; Desc = 'Operation Savage Glory görevini bitir.'; Xbox = '12' }
    @{ Grade = 'G'; Name = 'A Long Road'; Desc = 'Oyunu %100 bitir.'; Xbox = '13' }
    @{ Grade = 'S'; Name = 'Cunning Stunts'; Desc = '250 akrobasi (stunt) yap.'; Xbox = '14' }
    @{ Grade = 'B'; Name = 'Master of None'; Desc = 'Her etkinlik türünü bir kez dene.'; Xbox = '15' }
    @{ Grade = 'S'; Name = 'The Shootist'; Desc = 'Bütün atış poligonu görevlerinde altın madalya al.'; Xbox = '16' }
    @{ Grade = 'B'; Name = 'Top Fun'; Desc = 'Her yerde bir Top Fun drone yarışı kazan.'; Xbox = '17' }
    @{ Grade = 'B'; Name = 'Earn Cash, Not Kudos'; Desc = '20 farklı yarış kazan.'; Xbox = '18' }
    @{ Grade = 'B'; Name = 'Baited My Tackle'; Desc = "Balık tutma yarışında Cal'i yen."; Xbox = '19' }
    @{ Grade = 'B'; Name = 'Stick Fiddler'; Desc = 'Bir atari oyununu bitir.'; Xbox = '20' }
    @{ Grade = 'B'; Name = 'Road to Rehabilitation'; Desc = "Andy'nin son görevini bitir."; Xbox = '21' }
    @{ Grade = 'B'; Name = 'This Was No Boat Accident'; Desc = "Kenton'ın son görevini bitir."; Xbox = '22' }
    @{ Grade = 'B'; Name = 'The Lone Rider'; Desc = "Billy'nin son görevini bitir."; Xbox = '23' }
    @{ Grade = 'S'; Name = 'Strangers & Freaks'; Desc = "Leonida'daki yabancıların 8 görev dizisini bitir."; Xbox = '24' }
    @{ Grade = 'B'; Name = 'Supply & Demand'; Desc = "Randy'nin son görevini bitir."; Xbox = '25' }
    @{ Grade = 'B'; Name = 'Spin On This!'; Desc = "Tyrone'un son görevini bitir."; Xbox = '26' }
    @{ Grade = 'B'; Name = 'Positive Mental Attitude'; Desc = "Leonida'daki bütün meditasyon noktalarında meditasyon yap."; Xbox = '27' }
    @{ Grade = 'B'; Name = 'Fair Game'; Desc = 'Bret için eşsiz bir hayvan avla.'; Xbox = '28' }
    @{ Grade = 'S'; Name = "Don't Touch My Deck"; Desc = '3 koleksiyon kartı setini tamamla.'; Xbox = '29' }
    @{ Grade = 'S'; Name = 'You WAiNKer!'; Desc = '100 yerde WAiNK yap.'; Xbox = '30' }
    @{ Grade = 'B'; Name = 'One Last Thing'; Desc = '50 meydan okuma (challenge) bitir.'; Xbox = '31' }
    @{ Grade = 'B'; Name = 'Hot Together'; Desc = 'Ortağınla 4 yıldızlı aranmadan kurtul.'; Xbox = '32' }
    @{ Grade = 'B'; Name = 'Retail Therapy'; Desc = 'Ortağınla aranma seviyesini kaybetmeden art arda 3 dükkan soy.'; Xbox = '33' }
    @{ Grade = 'B'; Name = 'Whip It Good'; Desc = '100 araç keşfet.'; Xbox = '34' }
    @{ Grade = 'B'; Name = 'Gunslinger'; Desc = 'Tek bir Combat Focus kullanımında 5 düşman indir.'; Xbox = '35' }
    @{ Grade = 'B'; Name = 'Catch Me If You Can'; Desc = "VCIA'dan plansız bir ayrılış yap."; Xbox = '36' }
    @{ Grade = 'B'; Name = 'Challenging Tank'; Desc = "Bu Rhino'ların içi biraz sıcak."; Xbox = '37' }
    @{ Grade = 'B'; Name = 'Sneakthief'; Desc = 'Bir kuyumcuyu fark edilmeden soy.'; Xbox = '38' }
    @{ Grade = 'S'; Name = 'Maximum Withdrawal'; Desc = '5 banka kasası soy ve kaç.'; Xbox = '39' }
    @{ Grade = 'B'; Name = 'A Classic Blitz Play'; Desc = 'Bir zırhlı araç soy ve kaç.'; Xbox = '40' }
    @{ Grade = 'B'; Name = 'The Goodtime State'; Desc = "Leonida'nın her yerini keşfet."; Xbox = '41' }
    @{ Grade = 'B'; Name = 'Pest Control'; Desc = 'Her çetenin bir yasa dışı işini soy.'; Xbox = '42' }
    @{ Grade = 'B'; Name = 'In The Beginning...'; Desc = "Ocean Beach'te manzaraya karşı bir kokteyl iç."; Xbox = '43' }
    @{ Grade = 'B'; Name = 'Capital Offense'; Desc = 'Bir araba galerisinden klasik şekilde camı kırarak çık.'; Xbox = '44' }
    @{ Grade = 'B'; Name = "Let's Go Bowling"; Desc = "Kolt & Associates'in bowling salonunda işi bitir."; Xbox = '45' }
    @{ Grade = 'B'; Name = 'Personal Best'; Desc = 'Herkese hitap eden bir ortaklık.'; Xbox = '46' }
    @{ Grade = 'B'; Name = 'Actions Speak Louder'; Desc = 'Yapılan seçimler (iyisi de kötüsü de).'; Xbox = '47' }
    @{ Grade = 'B'; Name = 'Bad Luck, I Guess'; Desc = 'İkinci seferde olur.'; Xbox = '48' }
    @{ Grade = 'B'; Name = 'The Truth Is Out There'; Desc = 'Az önce ne oldu böyle?'; Xbox = '49' }
    @{ Grade = 'B'; Name = 'Ten Pin'; Desc = 'Araçtan yakın dövüşle birini devir.'; Xbox = '50' }
    @{ Grade = 'B'; Name = 'Dime on the Dollar'; Desc = "İşaretli banknotları bağlantıların üzerinden aklayarak 250.000 $ kazan."; Xbox = '51' }
    @{ Grade = 'B'; Name = 'Treat Yo Self'; Desc = 'Bütün dükkanlarda toplam 100.000 $ harca.'; Xbox = '52' }
    @{ Grade = 'B'; Name = 'Little Boxes'; Desc = 'Bütün garaj mülklerini satın al.'; Xbox = '53' }
    @{ Grade = 'B'; Name = 'On the Spot'; Desc = "Scooter Bros uygulamasına 10 araç kaydet."; Xbox = '54' }
)

# Oyunun gönderdiği kayıtlar: her başarım numarası için en yüksek yüzde ve ilk %100 olduğu zaman.
function Get-AchievementRecords([string]$Root) {
    $path = Join-Path $Root 'data\7952987A\basarimlar.txt'
    $by = @{}
    $lines = @(if (Test-Path -LiteralPath $path) { [IO.File]::ReadAllLines($path) })
    # Native sürümünün listesi (achievements.json): aynı numaralar, ikisinden ileride olan sayılır.
    $native = Join-Path $Root 'data-native\7952987A\achievements.json'
    if (Test-Path -LiteralPath $native) {
        try {
            foreach ($p in ([IO.File]::ReadAllText($native) | ConvertFrom-Json).entries.PSObject.Properties) {
                # (Kaydın içinde zaten olanların zamanı yazılmaz.)
                $lines += "$($p.Name)`t$($p.Value.percent)`t$(if ($p.Value.unlocked_at) { $p.Value.unlocked_at } else { 1 })"
            }
        } catch { }
    }
    foreach ($line in $lines) {
        $f = $line -split "`t"
        if ($f.Count -lt 3) { continue }
        $pct = 0; [void][int]::TryParse($f[1], [ref]$pct)
        $t = [long]0; [void][long]::TryParse($f[2], [ref]$t)
        $old = $by[$f[0]]
        if (-not $old) { $by[$f[0]] = [pscustomobject]@{ Id = $f[0]; Percent = $pct; Unlocked = $(if ($pct -ge 100) { $t } else { 0 }) } }
        else {
            if ($pct -gt $old.Percent) { $old.Percent = $pct }
            if ($pct -ge 100 -and $old.Unlocked -le 1) { $old.Unlocked = $t }
        }
    }
    return $by
}
