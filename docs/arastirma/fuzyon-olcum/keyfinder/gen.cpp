// key_keyfinder.rs'in C++ başvuru sınamasının sesi: libKeyFinder'ın deneme yardımcısıyla (tests/_testhelpers.cpp
// sine_wave) üretilir. Kullanım: gen 0|1 <çıktı.f32> (0: 44,1 kHz La–Do–Mi 1 sn; 1: 48 kHz stereo 3 sn + 7 örnek).
#include <cmath>
#include <cstdio>
#include <cstdlib>
#define PI 3.1415926535897932384626433832795
float sine_wave(unsigned int index, float frequency, unsigned int sampleRate, unsigned int magnitude) {
  return magnitude * sin(index * frequency / sampleRate * 2.0 * PI);
}
int main(int argc, char** argv) {
  int mode = atoi(argv[1]);
  FILE* f = fopen(argv[2], "wb");
  if (mode == 0) { // 44.1k mono 1 sn La-Do-Mi
    for (unsigned i = 0; i < 44100; i++) {
      float s = 0; s += sine_wave(i, 440.0, 44100, 1); s += sine_wave(i, 523.2511, 44100, 1); s += sine_wave(i, 659.2551, 44100, 1);
      fwrite(&s, 4, 1, f);
    }
  } else { // 48k stereo 3 sn: sol Re-Fa-La, sağ La-Do#-Mi (yarım genlik)
    for (unsigned i = 0; i < 3 * 48000 + 7; i++) {
      float l = 0; l += sine_wave(i, 293.6648, 48000, 1); l += sine_wave(i, 349.2282, 48000, 1); l += sine_wave(i, 440.0, 48000, 1);
      float r = 0; r += sine_wave(i, 220.0, 48000, 1); r += sine_wave(i, 277.1826, 48000, 1); r += sine_wave(i, 329.6276, 48000, 1);
      r *= 0.5f;
      fwrite(&l, 4, 1, f); fwrite(&r, 4, 1, f);
    }
  }
  fclose(f);
}
