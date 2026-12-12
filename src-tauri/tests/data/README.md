# Test verisi

Bu klasördeki ses dosyaları proje için **ffmpeg ile üretilmiş sentetik sinyallerdir**; hiçbir
kayıttan alınmamıştır ve projenin lisansı (GPL-3.0) altındadır.

`uc-uc-ton.*`: 22 050 Hz mono, arka arkaya üç ton (440 Hz, 880 Hz, 1760 Hz; her biri 1 sn).
Etiketler: başlık "Üç Ton", sanatçı "Lyraska Test", albüm "Deneme Albümü", albüm sanatçısı "Lyraska",
parça 3/9, disk 1/2.

Yeniden üretmek için:

```sh
SRC="sine=frequency=440:duration=1:sample_rate=22050[a];sine=frequency=880:duration=1:sample_rate=22050[b];sine=frequency=1760:duration=1:sample_rate=22050[c];[a][b][c]concat=n=3:v=0:a=1,volume=0.5"
ffmpeg -filter_complex "$SRC" -ac 1 -c:a libmp3lame -b:a 64k -metadata title="Üç Ton" -metadata artist="Lyraska Test" -metadata album="Deneme Albümü" -metadata album_artist="Lyraska" -metadata track="3/9" -metadata disc="1/2" uc-uc-ton.mp3
ffmpeg -filter_complex "$SRC" -ac 1 -c:a aac -b:a 64k -metadata title="Üç Ton" -metadata artist="Lyraska Test" -metadata album="Deneme Albümü" -metadata album_artist="Lyraska" -metadata track="3/9" -metadata disc="1/2" uc-uc-ton.m4a
ffmpeg -filter_complex "$SRC" -ac 1 -c:a libvorbis -q:a 2 -metadata title="Üç Ton" -metadata artist="Lyraska Test" -metadata album="Deneme Albümü" -metadata album_artist="Lyraska" -metadata track="3/9" -metadata disc="1/2" uc-uc-ton.ogg
ffmpeg -filter_complex "$SRC" -ac 1 -c:a flac -metadata title="Üç Ton" -metadata artist="Lyraska Test" -metadata album="Deneme Albümü" -metadata album_artist="Lyraska" -metadata track="3/9" -metadata disc="1/2" uc-uc-ton.flac
```

`uc-uc-ton.opus`, `uc-uc-ton.webm`: aynı üç ton, Opus (libopus, 32 kb/sn); Opus her zaman 48 kHz çözülür.
WebM, YouTube'dan inen dosyalar gibi 48 kHz yazılır (yoksa ffmpeg başlığa 24 kHz yazar). Etiketler yukarıdakilerle
aynı:

```sh
SRC="sine=frequency=440:duration=1:sample_rate=22050[a];sine=frequency=880:duration=1:sample_rate=22050[b];sine=frequency=1760:duration=1:sample_rate=22050[c];[a][b][c]concat=n=3:v=0:a=1,volume=0.5"
TAGS=(-metadata title="Üç Ton" -metadata artist="Lyraska Test" -metadata album="Deneme Albümü" -metadata album_artist="Lyraska" -metadata track="3/9" -metadata disc="1/2")
ffmpeg -filter_complex "$SRC" -ac 1 -c:a libopus -b:a 32k "${TAGS[@]}" uc-uc-ton.opus
ffmpeg -filter_complex "$SRC" -ac 1 -ar 48000 -c:a libopus -b:a 32k "${TAGS[@]}" uc-uc-ton.webm
```

`uzun.webm`, `uzun.opus`: 40 sn pembe gürültü (tekrarsız: sarmadan sonraki kayma tek anlamlı ölçülür), Opus 16 kb/sn.
WebM, YouTube dosyaları gibi çok kümeli (2 sn) ve Cues'lu; `.opus` ondan yt-dlp gibi kopyalanır (Ogg akışı 360 örnek
kaymalı başlar):

```sh
ffmpeg -f lavfi -i "anoisesrc=d=40:c=pink:r=48000:a=0.3:s=7,lowpass=f=6000" -ac 1 -c:a libopus -b:a 16k -cluster_time_limit 2000 uzun.webm
ffmpeg -i uzun.webm -c copy uzun.opus
```

`kazanc-0.opus`, `kazanc-0.webm`: 1 sn 1 kHz sinüs (tepe ≈ 0,031), Opus 32 kb/sn, çıkış kazancı 0. `kazanc-arti6.opus`, `kazanc-arti6.webm`
ve `kazanc-eksi6.opus`, `kazanc-eksi6.webm` aynı dosyaların OpusHead'indeki çıkış kazancı (Q7.8 dB, bayt 16–17, küçük uçlu) +6 dB (1536) ve −6 dB
(−1536) yapılmış kopyalarıdır (RFC 7845 §5.1: çözücü uygulamak zorundadır). Ogg'da başlık sayfasının CRC'si yeniden
hesaplanır, Matroska'da (CodecPrivate) CRC yoktur:

```sh
SRC="sine=frequency=1000:duration=1:sample_rate=48000,volume=0.25"
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libopus -b:a 32k kazanc-0.opus
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libopus -b:a 32k kazanc-0.webm
cat > yama.py <<'PY'
import struct, sys
src, dst, gain = sys.argv[1], sys.argv[2], int(sys.argv[3])  # gain: Q7.8 dB, 1536 = +6 dB
b = bytearray(open(src, 'rb').read())
i = b.find(b'OpusHead')
struct.pack_into('<h', b, i + 16, gain)
if b[:4] == b'OggS':  # ilk sayfanın CRC32'si (poly 0x04C11DB7, başlangıç 0, yansımasız)
    n = b[26]; size = 27 + n + sum(b[27:27 + n])
    b[22:26] = b'\0\0\0\0'
    crc = 0
    for x in b[:size]:
        crc ^= x << 24
        for _ in range(8):
            crc = ((crc << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if crc & 0x80000000 else (crc << 1) & 0xFFFFFFFF
    b[22:26] = struct.pack('<I', crc)
open(dst, 'wb').write(b)
PY
# kazanc-arti6.opus, kazanc-arti6.webm (+6 dB) ve kazanc-eksi6.opus, kazanc-eksi6.webm (−6 dB):
python3 yama.py kazanc-0.opus kazanc-arti6.opus 1536
python3 yama.py kazanc-0.webm kazanc-arti6.webm 1536
python3 yama.py kazanc-0.opus kazanc-eksi6.opus -1536
python3 yama.py kazanc-0.webm kazanc-eksi6.webm -1536
```

`kapakli.opus`: 1 sn 440 Hz Opus; içinde yt-dlp'nin `--embed-thumbnail`'i gibi gömülü kapak (OpusTags'te
`METADATA_BLOCK_PICTURE`, 8×8 düz renk PNG):

```sh
ffmpeg -f lavfi -i color=c=0x2B3F78:s=8x8 -frames:v 1 k.png
PIC=$(python3 -c "
import struct,base64
img=open('k.png','rb').read();m=b'image/png'
b=struct.pack('>II',3,len(m))+m+struct.pack('>IIIIII',0,8,8,24,0,len(img))+img
print(base64.b64encode(b).decode())")
ffmpeg -f lavfi -i "sine=frequency=440:duration=1:sample_rate=48000" -ac 1 -c:a libopus -b:a 16k -metadata title="Kapaklı" -metadata METADATA_BLOCK_PICTURE="$PIC" kapakli.opus
```

`sozlu.flac`, `sozlu.mp3`: 22 050 Hz mono, 1 sn 440 Hz; içlerine gömülü zamanlı sözler (LRC biçiminde, Türkçe
harflerle). FLAC'ta Vorbis yorumu `LYRICS`, MP3'te ID3v2.3 `USLT` çerçevesi (UTF-16, dil `tur`). ffmpeg MP3'e `USLT`
yazmadığı için etiket Python ile kurulup ffmpeg'in etiketsiz MP3'ünün önüne eklenir:

```sh
SRC="sine=frequency=440:duration=1:sample_rate=22050"
LYR=$'[00:00.20]Üç ton şarkısı\n[00:00.60]ğüşıöç'
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a flac -metadata LYRICS="$LYR" sozlu.flac
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libmp3lame -b:a 32k -write_id3v2 0 -write_xing 0 duz.mp3
python3 - <<'PY'
import struct
lyr = "[00:00.20]Üç ton şarkısı\n[00:00.60]ğüşıöç"
u16 = lambda s: b"\xff\xfe" + s.encode("utf-16-le")
body = b"\x01" + b"tur" + u16("") + b"\x00\x00" + u16(lyr)
frame = b"USLT" + struct.pack(">I", len(body)) + b"\x00\x00" + body
n = len(frame)
size = bytes([(n >> 21) & 0x7F, (n >> 14) & 0x7F, (n >> 7) & 0x7F, n & 0x7F])
open("sozlu.mp3", "wb").write(b"ID3\x03\x00\x00" + size + frame + open("duz.mp3", "rb").read())
PY
rm duz.mp3
```

`kanal-6-1.m4a`, `kanal-7-1.m4a`: 8 kHz, 0,05 sn ALAC (16 bit), 6.1 (arkada) ve 7.1 (geniş) düzen. k. kanal (ffmpeg'in
sırası: sol, sağ, orta, LFE, arka sol, arka sağ, sonra arka orta ya da öndeki iç sol/sağ) sabit k/16 değerini taşır;
kayıpsız olduğu için çözülen değer tam aynıdır. Her kanalın yerinde çözüldüğünü denetler
(`decode::tests::alac_6_1_ve_7_1_kanallari_yerinde_cozulur`):

```sh
ffmpeg -f lavfi -i "aevalsrc=0.0625|0.125|0.1875|0.25|0.3125|0.375|0.4375:s=8000:d=0.05:c=6.1(back)" -c:a alac -sample_fmt s16p kanal-6-1.m4a
ffmpeg -f lavfi -i "aevalsrc=0.0625|0.125|0.1875|0.25|0.3125|0.375|0.4375|0.5:s=8000:d=0.05:c=7.1(wide)" -c:a alac -sample_fmt s16p kanal-7-1.m4a
```

`kanal-6-1.caf`: aynı 6.1 ALAC, CAF kabında; `chan` öbeği Apple araçlarının yazdığı `AAC_6_1` etiketine
(`142 << 16 | 7`) çevrildi. symphonia bu etiketi tanımaz, kabın düzenini kanal sayısından uydurur; düzeltmenin kaba
değil çözücüye baktığını denetler:

```sh
ffmpeg -i kanal-6-1.m4a -c copy k61.caf
python3 - k61.caf kanal-6-1.caf <<'PY'
import struct, sys
d = bytearray(open(sys.argv[1], "rb").read()); i = 8
while i < len(d):
    tag, n = bytes(d[i:i + 4]), struct.unpack(">q", d[i + 4:i + 12])[0]
    if tag == b"chan":
        d[i + 12:i + 20] = struct.pack(">II", (142 << 16) | 7, 0)
    if n < 0:
        break
    i += 12 + n
open(sys.argv[2], "wb").write(d)
PY
rm k61.caf
```

`kanal-4-lfe.flac`, `kanal-5-1-yan.flac`: 8 kHz, 0,05 sn, 16 bit FLAC; k. kanal sabit k/16. İlki 4 kanal sol, sağ, orta,
LFE (`WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0xf`; symphonia etiketi okumaz, düzeni kanal sayısından uydurup dörtlü sanardı).
İkincisi 5.1 yan (`0x60f`: sol, sağ, orta, LFE, yan sol, yan sağ); ffmpeg'in FLAC kodlayıcısı bu maskeyi yazamaz, bu yüzden
5.1'in (`0x3f`) etiketi betikle `0x60f` yapıldı (etiket bloğunun uzunlukları yeniden yazılır). Maske etiketinin okunduğunu
denetler (`decode::tests::flac_kanal_maskesi_etiketten_okunur`):

```sh
ffmpeg -f lavfi -i "aevalsrc=0.0625|0.125|0.1875|0.25:s=8000:d=0.05:c=FL+FR+FC+LFE" -c:a flac -sample_fmt s16 kanal-4-lfe.flac
ffmpeg -f lavfi -i "aevalsrc=0.0625|0.125|0.1875|0.25|0.3125|0.375:s=8000:d=0.05:c=5.1" -c:a flac -sample_fmt s16 k51.flac
python3 - k51.flac kanal-5-1-yan.flac <<'PY'
import struct, sys
d = bytearray(open(sys.argv[1], "rb").read()); i = 4
while True:
    h = d[i]; n = int.from_bytes(d[i+1:i+4], "big")
    if h & 0x7f == 4:  # VORBIS_COMMENT
        body = bytes(d[i+4:i+4+n])
        old = b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3f"
        j = body.index(old) - 4
        new = b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x60f"
        body = body[:j] + struct.pack("<I", len(new)) + new + body[j+4+len(old):]
        d[i:i+4+n] = bytes([h]) + len(body).to_bytes(3, "big") + body
        break
    i += 4 + n
open(sys.argv[2], "wb").write(d)
PY
rm k51.flac
```

`kanal-4-tanimli.caf`: 8 kHz, 0,05 sn, 16 bit (küçük endian) PCM CAF, 4 kanal; `chan` öbeği kanalları tek tek tanımlar
(`UseChannelDescriptions`) ve dosyadaki sıra LFE, orta, sağ, sol (k. kanal sabit k/16, yani sol = 4/16). ffmpeg bu öbeği
yazamadığı için dosya betikle yazıldı. Kanalların aygıt sırasına (sol, sağ, orta, LFE) konduğunu denetler
(`decode::tests::caf_kanal_tanimlari_yerine_konur`):

```sh
python3 - kanal-4-tanimli.caf <<'PY'
import struct, sys
ch, frames = 4, 400
desc = struct.pack(">d4sIIIII", 8000.0, b"lpcm", 2, ch * 2, 1, ch, 16)  # küçük endian
labels = [4, 3, 2, 1]  # LFE, orta, sağ, sol (kCAFChannelLabel_*)
chan = struct.pack(">III", 0, 0, len(labels)) + b"".join(struct.pack(">IIfff", l, 0, 0, 0, 0) for l in labels)
frame = b"".join(struct.pack("<h", (k + 1) * 2048) for k in range(ch))
data = struct.pack(">I", 0) + frame * frames
out = b"caff" + struct.pack(">HH", 1, 0)
for tag, body in ((b"desc", desc), (b"chan", chan), (b"data", data)):
    out += tag + struct.pack(">q", len(body)) + body
open(sys.argv[1], "wb").write(out)
PY
```

`milkdrop/lyraska-parlama.milk`: bu proje için yazılmış (GPL-3.0) küçük bir MilkDrop 2 görseli (preset); ses değil.
Bir dalga, bir beşgen ve denklemler içerir; saniyede dört kez tersine döner (eskiden güvenli modun parlama
ölçümü içindi; o mod 11 Aralık 2026'da kaldırıldı). Yalnızca ayrıştırıcı testinde ve sahne denetiminde kullanılır,
programla dağıtılmaz.
`milkdrop/lyraska-parlama.json`: Rust ayrıştırıcısının bu dosyadan ürettiği Butterchurn JSON'u
(`milkdrop::tests::ornek_gorsel_beklenen_jsona_cevrilir` aynı olduğunu denetler; sahne denetiminin sahte çekirdeği
bunu döndürür).
`milkdrop/lyraska-dongu.milk` (+ `.json`): yine bu proje için yazılmış; denklemindeki çok büyük
`loop(2000000000, …)` programın döngü sınırıyla `loop(min(1048576, …), …)` olur. Sahne denetimi bu görselin programı
dondurmadan çizildiğini gerçek tarayıcıda denetler.

`tur-yil.*`, `tur-yil-v1.mp3`, `tur-yil-tdat.mp3`, `tur-yil-cok.mp3`: 0,2 sn 440 Hz; yalnızca tür ve yıl etiketini sınar. Her biçimin kendi
yazımı: `tur-yil.mp3` ID3v2.3 `TCON` "(13)", `TYER`/`TDAT` (tarih 15 Mart 2019); `tur-yil.flac` Vorbis `GENRE`
"Pop;Rock", `DATE` 2011 ve `ORIGINALDATE` 1971-06-01; `tur-yil.m4a` `genre` "Hip-Hop/Rap", `©day` 2005-06-07;
`tur-yil.ogg` `genre` "türk halk müziği", `DATE` "05.03.1987"; `tur-yil.webm` `GENRE` ve `DATE`. `tur-yil-v1.mp3`
yalnızca ID3v1 (tür numarası 13, yıl 1999; ffmpeg ID3v1 yazmadığı için baytlar elle eklenir), `tur-yil-tdat.mp3`
ID3v2.3'te `TDAT` "1503"ü `TYER` "2019"dan önce taşır (GGAA yıl sayılmamalı); `tur-yil-cok.mp3` ID3v2.3 `TCON` "(13)(17)" (symphonia bunu "(17)"ye indirir, ham değer okunmalı):

```sh
SRC="sine=frequency=440:duration=0.2:sample_rate=8000"
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libmp3lame -b:a 32k -id3v2_version 3 -metadata genre="(13)" -metadata date="2019-03-15" -metadata title="Etiketli" tur-yil.mp3
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a flac -metadata genre="Pop;Rock" -metadata date="2011" -metadata originaldate="1971-06-01" tur-yil.flac
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a aac -b:a 32k -metadata genre="Hip-Hop/Rap" -metadata date="2005-06-07" tur-yil.m4a
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libvorbis -q:a 0 -metadata genre="türk halk müziği" -metadata date="05.03.1987" tur-yil.ogg
ffmpeg -f lavfi -i "$SRC" -ac 1 -ar 48000 -c:a libopus -b:a 16k -metadata genre="Electronic" -metadata date="2020" tur-yil.webm
# Etiketsiz MP3 üstüne elle ID3: tur-yil-v1.mp3 = bare.mp3 + 128 baytlık ID3v1 (başlık "Eski Şarkı" Windows-1254,
# yıl "1999", tür baytı 13); tur-yil-tdat.mp3 = ID3v2.3 [TDAT "1503", TYER "2019", TIT2 "Tarihli"] + bare.mp3;
# tur-yil-cok.mp3 = ID3v2.3 [TCON "(13)(17)", TIT2 "Cok Tur"] + bare.mp3.
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libmp3lame -b:a 32k -write_id3v2 0 -write_id3v1 0 -write_xing 0 bare.mp3
```

`lame-gecikme.mp3`, `lame-gecikme-crc-bozuk.mp3`, `lame-gecikme-etiketsiz.mp3`: 44,1 kHz mono, 0,1 sn sessizlik + 0,4 sn
440 Hz (32 kb/sn MP3). İlk ikisinin ilk çerçevesi Info etiketi: LAME uzantısında başlangıç dolgusu 576, son dolgu 1 566.
ffmpeg kodlayıcı adına "Lavc…" yazar; symphonia o adda CRC'ye bakmadığı için ad "LAME3.100" yapılıp CRC (CRC-16,
çokterim 0xA001, başlangıç 0; çerçeve başından CRC alanına kadar, LAME'in `VbrTag.c`'si gibi) yeniden hesaplanır.
`lame-gecikme-crc-bozuk.mp3` aynı dosya, yalnızca CRC'nin ilk baytı ters: symphonia bu etiketi bütünüyle yok sayar,
FFmpeg gecikmeyi ve dolguyu yine kullanır. FFmpeg 6.1'in çözdüğü: ilk ikisi 22 050 örnek (ilk |x| > 0,05 örneği
4 412), etiketsiz 24 192 örnek (5 517). `formats.rs`'teki `lame_…` testleri bu sayıları bekler:

```sh
SRC="aevalsrc='if(gte(t,0.1),0.5*sin(2*PI*440*t),0)':s=44100:d=0.5"
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libmp3lame -b:a 32k -metadata title="Gecikme" lavc.mp3
ffmpeg -f lavfi -i "$SRC" -ac 1 -c:a libmp3lame -b:a 32k -metadata title="Gecikme" -write_xing 0 lame-gecikme-etiketsiz.mp3
python3 - <<'PY'
data = bytearray(open("lavc.mp3", "rb").read())
s = data[6:10]
frame = 10 + ((s[0] << 21) | (s[1] << 14) | (s[2] << 7) | s[3])
mono = data[frame + 3] >> 6 == 3
mpeg1 = (data[frame + 1] >> 3) & 3 == 3
tag = frame + 4 + ((17 if mono else 32) if mpeg1 else (9 if mono else 17))
assert data[tag:tag + 4] in (b"Info", b"Xing")
flags = int.from_bytes(data[tag + 4:tag + 8], "big")
ext = tag + 8 + sum(n for bit, n in ((1, 4), (2, 4), (4, 100), (8, 4)) if flags & bit)
data[ext:ext + 9] = b"LAME3.100"
def crc16(buf):
    crc = 0
    for byte in buf:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ 0xA001 if crc & 1 else crc >> 1
    return crc
at = ext + 34
data[at:at + 2] = crc16(data[frame:at]).to_bytes(2, "big")
open("lame-gecikme.mp3", "wb").write(data)
data[at] ^= 0xFF
open("lame-gecikme-crc-bozuk.mp3", "wb").write(data)
PY
rm lavc.mp3
```

`lame-gecikme-yan-bilgi.mp3`: `lame-gecikme.mp3`'nin Info çerçevesinde yan bilginin son baytı 0x01 yapılıp CRC yeniden
hesaplanmış kopyası. symphonia yan bilgisi sıfır olmayan etiketi tanımaz ve çerçeveyi ses paketi diye çözer; FFmpeg
etiketi yine tanır. FFmpeg 6.1'in çözdüğü yine 22 050 örnek, ilk |x| > 0,05 örneği 4 412:

```sh
python3 - <<'PY'
data = bytearray(open("lame-gecikme.mp3", "rb").read())
s = data[6:10]
frame = 10 + ((s[0] << 21) | (s[1] << 14) | (s[2] << 7) | s[3])
data[frame + 4 + 16] = 0x01  # mono MPEG-1: yan bilgi 17 bayt, son bayt
tag = frame + 4 + 17
flags = int.from_bytes(data[tag + 4:tag + 8], "big")
ext = tag + 8 + sum(n for bit, n in ((1, 4), (2, 4), (4, 100), (8, 4)) if flags & bit)
def crc16(buf):
    crc = 0
    for byte in buf:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ 0xA001 if crc & 1 else crc >> 1
    return crc
at = ext + 34
data[at:at + 2] = crc16(data[frame:at]).to_bytes(2, "big")
open("lame-gecikme-yan-bilgi.mp3", "wb").write(data)
PY
```

`kulaklik-paketi/`: kulaklık paketinin (`src/headphone_package.rs`) testleri için AutoEq `results/` klasör
düzeninde küçük, **özgün** bir deneme ağacı. Kulaklık adları ve süzgeç değerleri uydurmadır; hiçbir ölçümden
alınmamıştır (gerçek AutoEq verisi depoya girmez, bkz. `docs/LISANSLAR.md`). Kaynak klasör adları (oratory1990,
crinacle...) yalnızca AutoEq'in klasör düzenini ve öncelik sırasını sınamak içindir. İçinde bilerek bozuk bir
profil ("Bozuk Profil"), desteklenmeyen süzgeçli bir profil ve profil dosyası olmayan bir klasör vardır.
