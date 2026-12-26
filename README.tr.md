<p align="center"><img src="design/brand/app-icon.svg" width="112" height="112" alt="Yaltri ikonu"></p>

<h1 align="center">Yaltri</h1>

<p align="center">
  <b>Sistem tepsisinde bekleyen küçük bir araç kutusu.</b><br>
  Kısayola bas, aracı kullan, işin bitince kaybolsun.
</p>

<p align="center">
  <a href="https://github.com/emrebal98/yaltri/releases"><img src="https://img.shields.io/github/v/release/emrebal98/yaltri?include_prereleases" alt="Release"></a>
  <a href="https://github.com/emrebal98/yaltri/actions/workflows/ci.yml"><img src="https://github.com/emrebal98/yaltri/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License: GPL-3.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Türkçe</b></p>

<p align="center"><a href="#kurulum">Kurulum</a> · <a href="#araçlar">Araçlar</a> · <a href="#güncellemeler">Güncellemeler</a> · <a href="#ayarlar-ve-dosyalar">Ayarlar ve dosyalar</a></p>

Windows ve Linux'ta (Ubuntu, Arch) aynı görünür. Tek küçük bir programdır, yönetici izni istemez; internete yalnızca güncelleme denetlerken bağlanır.
*Yaltrı-* Göktürkçede "parıldamak" demek.

---

## Kurulum

### Windows

[**yaltri-windows-x86_64.exe**](https://github.com/emrebal98/yaltri/releases/latest/download/yaltri-windows-x86_64.exe) dosyasını indir ve çalıştır.
Bu kadar: Yaltri kendini kullanıcın için kurar (yönetici izni gerekmez), Başlat menüsüne eklenir ve tepside belirir.
Güncellemeler kendiliğinden kurulur: [Güncellemeler](#güncellemeler) bölümüne bak.

> İlk açılışta Windows "bilinmeyen yayıncı" uyarısı gösterebilir: **Ek bilgi → Yine de çalıştır**.

### Linux

```sh
curl -fsSL https://github.com/emrebal98/yaltri/releases/latest/download/install.sh | sh
```

Script Yaltri'yi `~/.local/bin` içine koyar ve başlatır; Yaltri kendini uygulama menüsüne ekler ve tepside belirir.
Eksik bir sistem kütüphanesi varsa script kurulum komutunu söyler.
Güncellemeler kendiliğinden kurulur: [Güncellemeler](#güncellemeler) bölümüne bak.

GNOME'da tepsi ikonu için AppIndicator eklentisi gerekir (Ubuntu'da hazır gelir).

---

## Araçlar

| | Araç | Kısayol | |
|---|---|---|---|
| 🔎 | **[Arama](#-arama)** | `Super+Shift+F` | Uygulamalar, dosyalar ve oyunlar tek kutuda; içinde hesap makinesi |
| 🎨 | **[Renk seçici](#-renk-seçici)** | `Super+Shift+C` | Ekranın herhangi bir yerinden renk al, 9 formatta kopyala |
| 🔋 | **[Pil durumu](#-pil-durumu)** | | Kablosuz fare ve kulaklığının şarjı tepside |
| 🎵 | **[Medya](#-medya)** | sen seçersin | Medya tuşları son çalana değil, seçtiğin oynatıcıya gider |

Arama ve renk seçici baştan açıktır; pil durumu ve medya **Ayarlar**'dan açana kadar kapalıdır.
Her araç oradan kapatılabilir, her kısayol değiştirilebilir (tepsi ikonuna sağ tık → Ayarlar).
Yaltri ilk açılıştan itibaren sistemle birlikte başlar; **Ayarlar → Genel → Sistem açılışında başlat**'tan kapatabilirsin.

### 🔎 Arama

Uygulamalar, dosyalar ve oyunlar tek kutuda; içinde hesap makinesi de var: `2^10`, `5 km to mi`, `=pi`.
Yazdıkça sonuçlar gelir; `Enter` sonucu açar ya da cevabı kopyalar.

<p align="center"><img src="docs/media/launcher.gif" width="680" alt="Yaltri arama kutusu: 2^10 sonucu 1024, /a note ise Notepad, Sticky Notes ve OneNote'u listeler"></p>

| Tuş | |
|---|---|
| `↑` `↓` | Sonuçlar arasında gez |
| `Enter` | Aç |
| `Ctrl+Enter` | Dosyanın bulunduğu klasörü aç |
| `Tab` / `Shift+Tab` | Filtre değiştir: Tümü, Uygulamalar, Dosyalar, Oyunlar |
| `Backspace` (kutu boşken) | Filtreyi kaldır |
| `Esc` | Kapat |

Yazarken filtrelemek için başa kısaltma ve boşluk yaz: `/u ` uygulama, `/d ` dosya, `/o ` oyun
(`/a`, `/f`, `/g` de çalışır). Filtre açıkken kutu boşsa o türdeki her şey listelenir, örneğin bütün oyunların.

- **Uygulamalar:** Başlat menüsündeki ve mağazadan kurulan uygulamalar, Linux'ta kurulu masaüstü uygulamaları.
- **Dosyalar:** Yaltri bilgisayarındaki dosya adlarını kendi index'inde tutar, milyonlarca dosyada bile anında bulur.
  İlk tarama birkaç dakika sürebilir, sonra değişiklikleri kendisi takip eder.
  Linux'ta çok fazla klasör içeren ev klasörleri canlı izlenmez, saatte bir yeniden taranır;
  böylece Yaltri diğer programların da ihtiyaç duyduğu sistem dosya izleme limitini tüketmez.
- **Oyunlar:** Steam, Xbox / PC Game Pass, Epic Games, Riot Games, GOG, Ubisoft Connect, EA app;
  Linux'ta Steam, Heroic ve Lutris. Oyunlar kendi launcher'ları üzerinden açılır.
- **Hesap:** Matematik, birim çevirme ve sabitler. Sık kullandıkların listede üste çıkar.

### 🎨 Renk seçici

Ekranın herhangi bir yerinden renk al, tam pikseli tutturmak için fare tekerleğiyle yakınlaş,
HEX, RGB, HSL, OKLCH ya da beş başka formatta kopyala.

<p align="center"><img src="docs/media/color-picker.gif" width="720" alt="Renk seçme: kod ve ad imleci izler, fare tekerleği bir köşede büyüteci açar, tıklayınca editör dokuz formatı ve geçmişi gösterir"></p>


- İmlecin yanında rengin kodu ve adı görünür.
- **Fare tekerleği** ile büyüteci aç, yakınlaştır, uzaklaştır.
- **Sol tık** rengi seçer ve kopyalar. **Sağ tık** veya `Esc` vazgeçer.
- Seçimden sonra açılan editörde renk geçmişi, açık/koyu tonlar ve 9 format var:
  HEX, RGB, HSL, HSV, OKLCH, CMYK, HWB, Decimal, Float.
  Seçimde kopyalanacak format **Ayarlar → Renk seçici**'den belirlenir.

### 🔋 Pil durumu

Kablosuz fare ve kulaklığının şarjı sistem tepsisinde. **Ayarlar**'dan açana kadar kapalıdır.

- Açık olan her cihazın kendi tepsi simgesi olur, üstünde şarj yüzdesi yazar ve dakikada bir yenilenir.
  Şarj olurken sayı yeşil, %20 ve altında kırmızıdır. Simgeye tıklayınca tüm cihazlar görünür;
  kulaklıklarda her biri ayrı ya da "kutuda" yazar.
- Bluetooth fare, klavye ve kulaklıklar: Windows'un Bluetooth ayarlarında gösterdiği seviye, Linux'ta UPower'ınki
  (Logitech alıcılarını da kapsar). Eşleşmiş ama bağlı olmayan cihaz gösterilmez.
- Unifying, Lightspeed ya da Bolt alıcılı veya doğrudan bağlı Logitech fare, klavye ve kulaklıklar
  (HID++; Linux'ta UPower üzerinden).
- Kendi USB alıcısıyla bağlananlar: ATK ve Pulsar fareler, SteelSeries Arctis GameBuds ve
  [HeadsetControl](https://github.com/Sapd/HeadsetControl)'ün düz bir istekle okuduğu kablosuz kulaklıklar:
  SteelSeries Arctis 1, 7, 7X, 7P, 7+, 9, Pro Wireless ve Nova 3P/3X, 5/5X, 7/7P, Pro Wireless; Corsair Void ve
  diğer eski Corsair kablosuz kulaklıklar; HyperX Cloud II Wireless, Cloud Flight, Cloud Alpha Wireless; Logitech
  G533, G535, G633, G635, G733, G933, G935, G PRO / PRO X / PRO X 2; Jabra Link 380/390, Evolve2 65 Flex,
  Evolve3 75; FIFINE HT6, MCHOSE X9, V9 Pro; Lenovo Wireless VoIP Headset.
- Windows 11 yeni tepsi simgelerini ^ okunun altına koyar; görünür kalmaları için saatin yanına sürükle.
- Linux'ta alıcıları okumak için udev kuralı gerekir; **Ayarlar › Pil durumu** bunu ekleyen komutu kopyalar.

### 🎵 Medya

Bir tarayıcı sekmesi, bir müzik uygulaması ve bir video aynı anda açıkken oynat-duraklat tuşu en son çalana gider.
Yaltri oynat-duraklat, sonraki ve önceki komutlarını bunun yerine senin seçtiğin oynatıcıya gönderir.
**Ayarlar → Medya**'dan açana kadar kapalıdır.

- **Oynatıcılar:** şu an çalışan oynatıcılardan ekle ve sırala; listede çalışan ilk oynatıcı kontrol edilir.
  **Çalan oynatıcıyı öne al** açıkken Yaltri bunun yerine listedeki hangisi çalıyorsa onu kontrol eder;
  birkaç müzik uygulaması arasında gidip geliyorsan işe yarar.
- **Kısayollar:** oynat-duraklat, sonraki ve önceki için kendi tuşlarını ata; başta hiçbiri atanmamıştır.
- **Medya tuşları:** ya da klavyenin kendi oynat-duraklat, sonraki ve önceki tuşlarını Yaltri'ye bırak.
  Tuşlar yalnızca listedeki bir oynatıcı çalışırken iş görür; GNOME'da Yaltri bu seçeneği kapattığında ya da
  kapandığında tuşları geri verir, diğer Wayland masaüstleri izin isteyebilir.
- Sistemin medya kontrollerinde görünen oynatıcılarla çalışır: Linux'ta MPRIS, Windows'ta ses düzeyinin yanındaki medya kontrolleri.

---

## Komut satırı

```sh
yaltri                    # arka planda başlat
yaltri --foreground       # terminalde kal, loglar burada
yaltri toggle launcher    # arama kutusunu aç / kapat
yaltri toggle picker      # renk seçiciyi aç
yaltri toggle battery     # pil durumunu göster
yaltri media play-pause   # ayrıca: next, previous
yaltri settings           # ayarları aç
yaltri quit               # kapat
yaltri update             # inen güncellemeyi kur (yoksa denetle)
yaltri uninstall          # kaldır (--purge: ayarlar ve geçmiş de)
```

## Linux'ta kısayollar

- **GNOME (X11 ve Wayland):** Yaltri kısayollarını GNOME'un özel kısayollarına kendisi ekler ve Ayarlar'la
  senkron tutar. GNOME aynı tuşları zaten kullanıyorsa (örneğin `Super+Space` klavye dilini değiştirir),
  Yaltri çalıştığı sürece onları devralır; kısayolu değiştirince veya çıkınca geri verir.
- **KDE Plasma, Hyprland ve global kısayol portalı olan diğer Wayland masaüstleri:** Yaltri kısayollarını
  masaüstüne kaydeder. İlk seferde masaüstü onay ister ve başka tuş seçmene izin verebilir; sonrasında
  kısayolları masaüstünün kendi kısayol ayarlarından değiştirirsin.
- **Sway ve bu portalı olmayan diğer masaüstleri:** komutu config dosyana bağla, örneğin
  `bindsym $mod+Shift+f exec yaltri toggle launcher` (ve `yaltri toggle picker`).

---

## Güncellemeler

Yaltri günde bir kez yeni sürüm var mı diye bakar ve varsa arka planda indirir. Hazır olunca tepsi
menüsünde ve **Ayarlar → Hakkında**'da **Güncellemeyi yükle** çıkar; tıklayınca Yaltri birkaç saniyede
güncellenip yeniden açılır. Günlük denetimi **Ayarlar → Genel**'den kapatabilirsin; Ayarlar → Hakkında'daki
buton yine istediğinde denetler. Linux'ta bu, `install.sh` ile kurulan kopya için çalışır; paket yöneticisiyle
kurulan kopyayı paket yöneticisi günceller.
Ayarlar → Hakkında, kurmadan önce ve güncellemeden sonra yenilikleri gösterir.

## Ayarlar ve dosyalar

|  | Windows | Linux |
|---|---|---|
| Ayarlar | `%APPDATA%\yaltri\config\settings.toml` | `~/.config/yaltri/settings.toml` |
| Index, geçmiş, loglar | `%LOCALAPPDATA%\yaltri\data` | `~/.local/share/yaltri` |

**Kaldırmak için:** `yaltri uninstall` çalıştır (Windows'ta Ayarlar → Uygulamalar → Yüklü uygulamalar → Yaltri → **Kaldır** da olur).
Yaltri'nin kurduğu her şeyi siler ve ayarların ile geçmişin de silinsin mi diye sorar; `--purge` sormadan siler.

---

## Geliştirme

Katkıya açığız: hata bildirimi ve öneriler için [issue](https://github.com/emrebal98/yaltri/issues) açabilirsin.
Ortam kurulumu, sık kullanılan komutlar, proje yapısı, commit kuralları ve sürüm yayınlama [CONTRIBUTING.md](CONTRIBUTING.md) dosyasında (İngilizce).

---

## Lisans

Copyright (C) 2026 Yaltri katkıcıları.

Yaltri özgür bir yazılımdır: [GNU Genel Kamu Lisansı v3.0 veya sonrası](LICENSE) şartlarıyla kullanabilir,
inceleyebilir, paylaşabilir ve değiştirebilirsin. Değiştirilmiş bir sürümü ya da Yaltri'nin kodundan yapılmış
bir programı dağıtırsan, kaynak kodunu da aynı lisansla paylaşmak zorundasın.

İkonlar [Lucide](https://lucide.dev)'dan ([ISC](assets/icons/LICENSE)).
