// libKeyFinder (mixxxdj/libkeyfinder 941e517, GPL-3.0) sürücüsü; Rust aktarımının eşdeğerlik ölçümü için
// (../ON-KAYIT-KEYFINDER-RUST.md). Derleme: g++ -O2 -std=c++11 -I<libkeyfinder>/src surucu.cpp <libkeyfinder>/src/*.cpp -lfftw3
// Kullanım: surucu <ses.f32> <kanal> <hız>; ses küçük sonlu f32, kanallar iç içe.
// Çıktı (tek satır): key_t, çerçeve sayısı, 72 kroma, 24 kosinüs benzerliği (key_t sırası), analiz süresi (sn).
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <vector>
#include "keyfinder.h"
#include "toneprofiles.h"
int main(int argc, char** argv) {
  if (argc != 4) { fprintf(stderr, "kullanim\n"); return 2; }
  FILE* f = fopen(argv[1], "rb");
  if (!f) return 3;
  std::vector<float> buf;
  float tmp[65536];
  size_t n;
  while ((n = fread(tmp, sizeof(float), 65536, f)) > 0) buf.insert(buf.end(), tmp, tmp + n);
  fclose(f);
  unsigned ch = atoi(argv[2]), rate = atoi(argv[3]);
  KeyFinder::AudioData a;
  a.setFrameRate(rate);
  a.setChannels(ch);
  a.addToSampleCount(buf.size());
  for (size_t i = 0; i < buf.size(); i++) a.setSample(i, buf[i]);
  auto t0 = std::chrono::steady_clock::now();
  KeyFinder::KeyFinder k;
  KeyFinder::Workspace w;
  k.progressiveChromagram(a, w);
  k.finalChromagram(w);
  std::vector<double> cv = w.chromagram->collapseToOneHop();
  KeyFinder::key_t key = k.keyOfChromagram(w);
  double sec = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
  // Mixxx'in yolu ile kütüphanenin tek çağrılık yolu aynı tonu vermeli.
  KeyFinder::key_t key2 = k.keyOfAudio(a); if (key2 != key) { fprintf(stderr, "keyOfAudio farkli\n"); return 4; }
  printf("%d %u", (int)key, w.chromagram->getHops());
  for (double v : cv) printf(" %.17g", v);
  // 24 puan
  KeyFinder::ToneProfile maj(KeyFinder::toneProfileMajor()), mnr(KeyFinder::toneProfileMinor());
  for (int i = 0; i < 12; i++) printf(" %.17g %.17g", maj.cosineSimilarity(cv, i), mnr.cosineSimilarity(cv, i));
  printf(" %.6f\n", sec);
  return 0;
}
