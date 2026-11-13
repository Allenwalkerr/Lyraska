// P6 zaman germe ölçümü: aday kütüphaneleri aynı biçimde, akış kipinde çalıştıran küçük araç.
// Ön kayıt: ../ON-KAYIT.md. Derleme: build.sh (her arka uç ayrı ikili: -DARKA_RB, -DARKA_SS, -DARKA_BUNGEE).
//
// Kullanım: germe_<arka> <ayar> <T> <giris.f32> <cikis.f32> [tekrar]
//   giriş/çıkış: başlıksız, iç içe (L R L R ...) 32 bit kayan nokta, 2 kanal, 44 100 Hz.
//   T: tempo çarpanı (çıktı süresi = girdi / T). Çıktı, kütüphanenin kendi API'siyle gecikmesi telafi edilmiş ve
//   round(N / T) kareye kesilmiş olarak yazılır. stdout'a tek satır JSON: süre, en kötü blok, bellek, gecikme.
// Ayar: rb için "r3" ya da "r2"; ss için "default" ya da "cheaper"; bungee için "basic".

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#if defined(ARKA_RB)
#include "rubberband/RubberBandStretcher.h"
#elif defined(ARKA_SS)
#include "signalsmith-stretch.h"
#elif defined(ARKA_BUNGEE)
#include "bungee/Bungee.h"
#else
#error "arka uç seçilmedi"
#endif

static const int CH = 2;
static const int SR = 44100;
static const int BLOCK = 1024;

struct Sonuc {
  std::vector<float> out[CH];  // kanal kanal
  double total_s = 0;          // işlem süresi (yalnızca kütüphane çağrıları)
  double worst_block_ms = 0;   // en uzun tek blok
  double latency_ms = 0;       // API'nin bildirdiği başlangıç gecikmesi
  long rss0_kb = 0, rss1_kb = 0;  // kurulumdan önce ve işlemin sonunda (kütüphane yaşarken)
};

using Saat = std::chrono::steady_clock;
static double ms(Saat::duration d) { return std::chrono::duration<double, std::milli>(d).count(); }

// Anlık yerleşik bellek (KB): /proc/self/statm (Linux). ru_maxrss tepe değer olduğu için kullanılmaz: tepe, girdinin
// dönüştürülmesi sırasında oluşur ve kütüphanenin belleğini örter.
static long rss_now_kb() {
  FILE *f = std::fopen("/proc/self/statm", "r");
  if (!f) return -1;
  long size = 0, res = 0;
  if (std::fscanf(f, "%ld %ld", &size, &res) != 2) res = -1;
  std::fclose(f);
  return res < 0 ? -1 : res * 4;  // 4 KB sayfa
}

#if defined(ARKA_RB)
static Sonuc calistir(const std::string &ayar, double T, const std::vector<float> *in, long n) {
  using RubberBand::RubberBandStretcher;
  Sonuc s;
  for (auto &o : s.out) o.reserve((size_t)(n / T) + 4 * SR);
  s.rss0_kb = rss_now_kb();
  RubberBandStretcher::Options opt = RubberBandStretcher::OptionProcessRealTime;
  // "r3" / "r2": ön kayıttaki ayar (kanallar ayrı, varsayılan). Sonda "t": OptionChannelsTogether (keşif).
  opt |= (ayar.rfind("r2", 0) == 0) ? RubberBandStretcher::OptionEngineFaster : RubberBandStretcher::OptionEngineFiner;
  if (ayar.size() == 3 && ayar[2] == 't') opt |= RubberBandStretcher::OptionChannelsTogether;
  RubberBandStretcher rb(SR, CH, opt, 1.0 / T, 1.0);
  rb.setMaxProcessSize(BLOCK);
  const long pad = (long)rb.getPreferredStartPad();
  const long delay = (long)rb.getStartDelay();
  s.latency_ms = 1000.0 * delay / SR;
  std::vector<float> zero(BLOCK, 0.f), buf[CH];
  for (auto &b : buf) b.assign(BLOCK * 8, 0.f);
  long dropped = 0;
  auto al = [&]() {
    for (;;) {
      int av = rb.available();
      if (av <= 0) return av;
      int k = std::min(av, (int)buf[0].size());
      float *p[CH] = {buf[0].data(), buf[1].data()};
      rb.retrieve(p, k);
      int bas = 0;
      if (dropped < delay) {
        bas = (int)std::min<long>(k, delay - dropped);
        dropped += bas;
      }
      for (int c = 0; c < CH; ++c) s.out[c].insert(s.out[c].end(), buf[c].begin() + bas, buf[c].begin() + k);
    }
  };
  // Baştaki dolgu (sessizlik), sonra bloklar.
  for (long done = 0; done < pad;) {
    int k = (int)std::min<long>(BLOCK, pad - done);
    const float *p[CH] = {zero.data(), zero.data()};
    auto t0 = Saat::now();
    rb.process(p, k, false);
    al();
    auto d = ms(Saat::now() - t0);
    s.total_s += d / 1000.0;
    s.worst_block_ms = std::max(s.worst_block_ms, d);
    done += k;
  }
  for (long pos = 0; pos < n; pos += BLOCK) {
    int k = (int)std::min<long>(BLOCK, n - pos);
    const float *p[CH] = {in[0].data() + pos, in[1].data() + pos};
    bool son = pos + k >= n;
    auto t0 = Saat::now();
    rb.process(p, k, son);
    al();
    auto d = ms(Saat::now() - t0);
    s.total_s += d / 1000.0;
    s.worst_block_ms = std::max(s.worst_block_ms, d);
  }
  while (al() != -1) {
  }
  s.rss1_kb = rss_now_kb();
  return s;
}
#endif

#if defined(ARKA_SS)
static Sonuc calistir(const std::string &ayar, double T, const std::vector<float> *in, long n) {
  Sonuc s;
  for (auto &o : s.out) o.reserve((size_t)(n / T) + 4 * SR);
  s.rss0_kb = rss_now_kb();
  signalsmith::stretch::SignalsmithStretch<float> st;
  if (ayar == "cheaper")
    st.presetCheaper(CH, (float)SR);
  else
    st.presetDefault(CH, (float)SR);
  const long inLat = st.inputLatency(), outLat = st.outputLatency();
  s.latency_ms = 1000.0 * (inLat + outLat) / SR;
  // Başlangıç: ilk inLat kare seek ile verilir (README "Seeking and starting"); çıktının ilk outLat karesi ön dolgudur.
  std::vector<float> zero(BLOCK + 8, 0.f), obuf[CH];
  for (auto &b : obuf) b.assign(BLOCK * 4 + 64, 0.f);
  long seekN = std::min(inLat, n);
  {
    const float *p[CH] = {in[0].data(), in[1].data()};
    auto t0 = Saat::now();
    st.seek(p, (int)seekN, T);
    s.total_s += ms(Saat::now() - t0) / 1000.0;
  }
  long dropped = 0;
  double hedefCikis = 0;  // şimdiye kadar istenmesi gereken çıktı (girdi / T)
  long verilen = 0;
  auto ekle = [&](int k) {
    int bas = 0;
    if (dropped < outLat) {
      bas = (int)std::min<long>(k, outLat - dropped);
      dropped += bas;
    }
    for (int c = 0; c < CH; ++c) s.out[c].insert(s.out[c].end(), obuf[c].begin() + bas, obuf[c].begin() + k);
  };
  // Girdinin geri kalanı + sonda inLat sessizlik (README "Ending"), sonra flush(outLat).
  const long toplam = (n - seekN) + inLat;
  std::vector<float> ib[CH];
  for (auto &b : ib) b.assign(BLOCK, 0.f);
  for (long pos = 0; pos < toplam; pos += BLOCK) {
    int k = (int)std::min<long>(BLOCK, toplam - pos);
    for (int c = 0; c < CH; ++c)
      for (int i = 0; i < k; ++i) {
        long j = seekN + pos + i;
        ib[c][i] = j < n ? in[c][j] : 0.f;
      }
    hedefCikis += k / T;
    int ok = (int)(std::llround(hedefCikis) - verilen);
    const float *ip[CH] = {ib[0].data(), ib[1].data()};
    float *op[CH] = {obuf[0].data(), obuf[1].data()};
    auto t0 = Saat::now();
    st.process(ip, k, op, ok);
    auto d = ms(Saat::now() - t0);
    s.total_s += d / 1000.0;
    s.worst_block_ms = std::max(s.worst_block_ms, d);
    verilen += ok;
    ekle(ok);
  }
  {
    float *op[CH] = {obuf[0].data(), obuf[1].data()};
    auto t0 = Saat::now();
    st.flush(op, (int)outLat);
    s.total_s += ms(Saat::now() - t0) / 1000.0;
    ekle((int)outLat);
  }
  s.rss1_kb = rss_now_kb();
  return s;
}
#endif

#if defined(ARKA_BUNGEE)
static Sonuc calistir(const std::string &, double T, const std::vector<float> *in, long n) {
  Sonuc s;
  for (auto &o : s.out) o.reserve((size_t)(n / T) + 4 * SR);
  s.rss0_kb = rss_now_kb();
  Bungee::Stretcher<Bungee::Basic> st({SR, SR}, CH);
  Bungee::Request req{};
  req.position = 0;
  req.speed = T;
  req.pitch = 1;
  req.reset = true;
  st.preroll(req);
  std::vector<float> gr;
  const long hedef = std::lround(n / T);
  long toplanan = 0;
  bool gecikmeYazildi = false;
  for (int guard = 0; guard < 10000000; ++guard) {
    auto t0 = Saat::now();
    Bungee::InputChunk ic = st.specifyGrain(req);
    const int len = ic.end - ic.begin;
    if ((int)gr.size() < len * CH) gr.assign((size_t)len * CH, 0.f);
    const int muteHead = std::max(0, -ic.begin);
    const int muteTail = std::max<long>(0, ic.end - n);
    for (int c = 0; c < CH; ++c)
      for (int i = 0; i < len; ++i) {
        long j = (long)ic.begin + i;
        gr[(size_t)c * len + i] = (j >= 0 && j < n) ? in[c][j] : 0.f;
      }
    st.analyseGrain(gr.data(), len, muteHead, muteTail);
    Bungee::OutputChunk oc{};
    st.synthesiseGrain(oc);
    auto d = ms(Saat::now() - t0);
    s.total_s += d / 1000.0;
    s.worst_block_ms = std::max(s.worst_block_ms, d);
    const double p0 = oc.request[0]->position, p1 = oc.request[1]->position;
    if (oc.frameCount > 0 && !std::isnan(p0) && p1 != p0) {
      // Karenin girdi konumu p0 → p1 arasında doğrusal; konumu 0'dan küçük kareler ön dolgudur.
      if (!gecikmeYazildi) {
        s.latency_ms = 0;  // tanecikli API: çıktı konumla damgalı; ön dolgu konumdan atılır
        gecikmeYazildi = true;
      }
      for (int i = 0; i < oc.frameCount && toplanan < hedef; ++i) {
        double pos = p0 + (p1 - p0) * i / oc.frameCount;
        if (pos < 0) continue;
        for (int c = 0; c < CH; ++c) s.out[c].push_back(oc.data[c * oc.channelStride + i]);
        ++toplanan;
      }
    }
    st.next(req);
    if (toplanan >= hedef) break;
    if (req.position > n + SR) break;
  }
  s.rss1_kb = rss_now_kb();
  return s;
}
#endif

int main(int argc, char **argv) {
  if (argc < 5) {
    std::fprintf(stderr, "kullanim: %s ayar T giris.f32 cikis.f32 [tekrar]\n", argv[0]);
    return 2;
  }
  std::string ayar = argv[1];
  double T = std::atof(argv[2]);
  int tekrar = argc > 5 ? std::atoi(argv[5]) : 1;
  FILE *f = std::fopen(argv[3], "rb");
  if (!f) return 3;
  std::fseek(f, 0, SEEK_END);
  long bytes = std::ftell(f);
  std::fseek(f, 0, SEEK_SET);
  long n = bytes / (sizeof(float) * CH);
  std::vector<float> il((size_t)n * CH);
  if (std::fread(il.data(), sizeof(float) * CH, n, f) != (size_t)n) return 4;
  std::fclose(f);
  std::vector<float> in[CH];
  for (int c = 0; c < CH; ++c) {
    in[c].resize(n);
    for (long i = 0; i < n; ++i) in[c][i] = il[(size_t)i * CH + c];
  }
  std::vector<float>().swap(il);
  // Çıktı tamponunu önceden ayır: bellek ölçümüne G/Ç tamponları girmesin.
  long hedef = std::lround(n / T);
  std::vector<float> yaz((size_t)hedef * CH, 0.f);

  Sonuc best;
  std::vector<double> worst;
  for (int r = 0; r < std::max(1, tekrar); ++r) {
    Sonuc s = calistir(ayar, T, in, n);
    worst.push_back(s.worst_block_ms);
    if (r == 0 || s.total_s < best.total_s) best = std::move(s);
  }
  std::sort(worst.begin(), worst.end());
  long m = std::min<long>(hedef, (long)best.out[0].size());
  for (long i = 0; i < m; ++i)
    for (int c = 0; c < CH; ++c) yaz[(size_t)i * CH + c] = best.out[c][i];
  FILE *g = std::fopen(argv[4], "wb");
  if (!g) return 5;
  std::fwrite(yaz.data(), sizeof(float) * CH, hedef, g);
  std::fclose(g);
  // Bellek: kütüphane yaşarken artan yerleşik bellek, eksi yazılan çıktı vektörleri.
  double outMb = (double)CH * best.out[0].size() * sizeof(float) / 1048576.0;
  double memMb = (best.rss1_kb - best.rss0_kb) / 1024.0 - outMb;
  std::printf(
      "{\"n_in\":%ld,\"n_out\":%ld,\"n_hedef\":%ld,\"sure_s\":%.6f,\"ses_s\":%.6f,\"rtf\":%.6f,"
      "\"en_kotu_blok_ms\":%.4f,\"gecikme_ms\":%.3f,\"bellek_mb\":%.2f}\n",
      n, (long)best.out[0].size(), hedef, best.total_s, (double)n / SR, best.total_s / ((double)n / SR),
      worst[worst.size() / 2], best.latency_ms, memMb);
  return 0;
}
