/**
 * WebGL2 şerit taslaklarının gölgelendiricileri (D neon, E 3B dalga, F yıldız tozu, G aurora). Her biri
 * tek bir tam tuval parça gölgelendiricisidir: ışık ve hâleler mesafeden hesaplanır (tek geçiş,
 * ek çizim yok). Tuval şeridin üstüne taşar (`uTrack` şeridin tuvaldeki yeri); yazının ve camın
 * önünde toplanarak (premultiplied alfa) çizilir. Parlaklık yalnızca `uGlow`, `uPulse`, `uBurst`
 * ile değişir (bkz. `stripLight.ts`).
 */
import type { StripStyle } from "./stripDraft";

export type GlStripStyle = Extract<StripStyle, "d" | "e" | "f" | "g">;

const PRELUDE = /* glsl */ `#version 300 es
precision highp float;
out vec4 outColor;

uniform vec2 uRes;
uniform vec4 uTrack;
uniform float uDpr;
uniform float uTime;
uniform float uHead;
uniform float uGlow;
uniform float uPulse;
uniform float uWobble;
uniform float uBurst;
uniform float uBurstAge;
uniform float uBurstX;
uniform float uBurstStrong;
// Drop efekti: 0 ışık patlaması, 1 şimşek, 2 süpernova.
uniform float uBurstKind;
// Sıradaki drop'a kalan süre (saniye; yoksa ya da güvenli modda büyük) ve güçlü mü.
uniform float uDropIn;
uniform float uDropInStrong;
uniform float uTension;
// Gerilimin ait olduğu drop'un yeri (yoksa −1; bkz. stripLight.ts tensionX) ve şarkının süresi (sn).
uniform float uTensionX;
uniform float uDuration;
// Renkler :root'tan (global.css --strip-*, --accent): beyaz-sıcak ışık, normal ve güçlü drop, kalan kısmın
// soğuk rengi, şimşek, kıvılcım.
uniform vec3 uHot;
uniform vec3 uDropNormal;
uniform vec3 uDropStrong;
uniform vec3 uCool;
uniform vec3 uArc;
uniform vec3 uSpark;
uniform float uSafe;
uniform sampler2D uEnergy;
uniform sampler2D uPalette;
uniform vec4 uDrops[24];
uniform int uDropCount;
uniform float uCuts[32];
uniform int uCutCount;

const float PI = 3.14159265;

float hash11(float p) { p = fract(p * 0.1031); p *= p + 33.33; p *= p + p; return fract(p); }
float hash21(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 w = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), w.x),
             mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), w.x), w.y);
}
float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) { v += a * noise(p); p = p * 2.03 + vec2(17.1, 9.2); a *= 0.5; }
  return v;
}
vec4 energyTex(float x) { return texture(uEnergy, vec2(clamp(x, 0.0, 1.0), 0.5)); }
float energy(float x) { return energyTex(x).r; }
vec3 palLow(float x) { return texture(uPalette, vec2(clamp(x, 0.0, 1.0), 0.25)).rgb; }
vec3 palHigh(float x) { return texture(uPalette, vec2(clamp(x, 0.0, 1.0), 0.75)).rgb; }
vec3 saturateColor(vec3 c, float s) { float l = dot(c, vec3(0.299, 0.587, 0.114)); return mix(vec3(l), c, s); }
// Drop rengi: kehribar (normal) ile pembe-beyaz (güçlü) arası.
vec3 dropColor(float strong) { return mix(uDropNormal, uDropStrong, strong); }
// Yumuşak ton eşleme: parlak çekirdekler beyaza kayar, hâleler doygun kalır.
vec3 tonemap(vec3 c) { return vec3(1.0) - exp(-c * 1.35); }

// Şerit koordinatları: u 0..1 şarkı boyunca, v 0 şeridin altı .. 1 üstü (üstte taşma > 1).
float trackU(vec2 px) { return (px.x - uTrack.x) / uTrack.z; }
float trackV(vec2 px) { return (px.y - uTrack.y) / uTrack.w; }
// Çalınan kısım (yumuşak kenarlı).
float pastMask(float u) { return clamp((uHead - u) * uTrack.z / (1.5 * uDpr) + 0.5, 0.0, 1.0); }
// Tuvalin üst kenarına yaklaşan ışık yumuşakça söner (kesik kenar görünmesin).
float topFade(float v) { float vMax = (uRes.y - uTrack.y) / uTrack.w; return smoothstep(vMax, vMax - 1.3, v); }
// Şeridin iki ucunda yumuşak sönüş.
float edgeFade(float u) { return smoothstep(-0.009, 0.03, u) * smoothstep(1.009, 0.97, u); }
// Gerilimin ait olduğu drop'un sırası (yoksa -1): varsayılan modda sıradaki drop; güvenli modda geçilen drop'un
// gerilimi sönene kadar o (işaret ve fitil tek karede başka drop'a atlamaz).
int tensionDrop() {
  if (uTensionX < 0.0) return -1;
  for (int i = 0; i < 24; i++) {
    if (i >= uDropCount) break;
    if (abs(uDrops[i].x - uTensionX) < 1e-5) return i;
  }
  return -1;
}
// Drop çalındı mı: 2 sn'de yumuşakça (işaretin parlaklığı tek karede sıçramasın).
float playedDrop(float x) { return clamp((uHead - x) * uDuration / 2.0, 0.0, 1.0); }
// Patlama kıvılcımları: başlangıç noktası o (piksel), yaş t (sn), n kıvılcım.
vec3 sparks(vec2 p, vec2 o, float t, float strong) {
  vec3 acc = vec3(0.0);
  if (uBurst < 0.003 || t > 2.0) return acc;
  // Kıvılcımların ulaşabileceği en uzak yer: dışındaki piksel hiç hesaplanmaz.
  float reachMax = (600.0 * t + 170.0 * t * t + 40.0) * uDpr;
  if (length(p - o) > reachMax) return acc;
  float life = clamp(1.0 - t / 2.0, 0.0, 1.0);
  for (int k = 0; k < 56; k++) {
    float fk = float(k);
    float ang = PI * (0.03 + 0.94 * hash11(fk * 7.13 + 1.0));
    float speed = (70.0 + 430.0 * pow(hash11(fk * 3.71 + 2.0), 1.6)) * (0.75 + 0.45 * strong) * uDpr;
    vec2 dir = vec2(cos(ang), sin(ang));
    float g = 330.0 * uDpr;
    vec2 pos = o + dir * speed * t + vec2(0.0, -0.5 * g * t * t);
    vec2 vel = dir * speed + vec2(0.0, -g * t);
    // Kıvılcım kısa bir iz bırakır: hız yönünde uzatılmış nokta. Uzaktaki kıvılcım atlanır.
    vec2 d = p - pos;
    float reach = 0.06 * length(vel) + 30.0 * uDpr;
    if (dot(d, d) > reach * reach) continue;
    vec2 n = normalize(vel + 1e-4);
    float along = dot(d, n);
    float across = dot(d, vec2(-n.y, n.x));
    float tail = clamp(-along / (0.06 * length(vel) + 1.0), 0.0, 1.0);
    float core = exp(-abs(across) / (1.5 * uDpr)) * exp(-max(along, 0.0) / (1.5 * uDpr)) *
      (along < 0.0 ? (1.0 - tail) : 1.0) * step(-0.06 * length(vel) - 1.0, along);
    core += exp(-length(d) / (6.0 * uDpr)) * 0.22;
    float tw = 0.65 + 0.35 * sin(t * 40.0 + fk * 2.1);
    vec3 col = mix(uSpark, dropColor(strong), hash11(fk + 9.0));
    acc += col * core * tw;
  }
  return acc * life * life * uBurst * 2.4;
}
// Drop patlaması (yalnızca varsayılan mod; güvenli modda uBurst 0): göz alan beyaz-sıcak çekirdek,
// renk kaymalı çift şok halkası, yukarı fışkıran ışık hüzmeleri, şerit boyunca anamorfik çizgi, iki
// yana koşan ışık dalgası ve kıvılcımlar. o: patlama noktası (piksel), tint: drop'un rengi.
vec3 lightBurst(vec2 px, vec2 o, vec3 tint) {
  if (uBurst < 0.003) return vec3(0.0);
  float t = uBurstAge;
  float s = uBurstStrong;
  float D = uDpr;
  vec2 rel = px - o;
  float r = length(rel);
  vec3 hot = uHot;
  vec3 acc = vec3(0.0);
  // Halkaların, hüzmelerin ve koşan dalganın dışında kalan piksel yalnızca kıvılcımlara bakar.
  float far = max(t * (1600.0 + 600.0 * s) * D, 600.0 * D);
  if (r > far && abs(rel.y) > 150.0 * D) return sparks(px, o, t, s);
  // Çekirdek: ilk an göz alır, hızla söner; arkasında renkli geniş ışık.
  acc += hot * exp(-r / ((34.0 + 46.0 * s) * D)) * exp(-t * 6.5) * 3.0;
  acc += tint * exp(-r / ((110.0 + 140.0 * s) * D)) * exp(-t * 2.6) * 1.1;
  // Şok halkaları: kırmızı, yeşil, mavi biraz farklı yarıçapta (renk sapması).
  for (int k = 0; k < 2; k++) {
    float fk = float(k);
    float R = t * (560.0 + 340.0 * s) * D * (1.0 - 0.42 * fk);
    float w = (2.5 + 9.0 * t) * D;
    vec3 ring = vec3(exp(-pow((r - R * 1.025) / w, 2.0)), exp(-pow((r - R) / w, 2.0)), exp(-pow((r - R * 0.975) / w, 2.0)));
    acc += mix(hot, tint, 0.35 + 0.3 * fk) * ring * exp(-t * 1.7) * (1.5 - 0.6 * fk);
  }
  // Işık hüzmeleri: yukarı doğru, açıyla değişen ışınlar; yayılma cephesiyle büyür.
  float ang = atan(rel.y, rel.x);
  float rays = pow(noise(vec2(ang * 16.0, 3.0 + s)), 3.0) + 0.8 * pow(noise(vec2(ang * 43.0, 9.0)), 5.0);
  float reach = t * (1000.0 + 600.0 * s) * D;
  float up = smoothstep(-24.0 * D, 10.0 * D, rel.y);
  acc += mix(tint, hot, 0.45) * rays * smoothstep(reach, reach * 0.15, r) * exp(-r / ((240.0 + 220.0 * s) * D)) * exp(-t * 2.0) * 2.2 * up;
  // Anamorfik çizgi: şerit boyunca yatay parlama.
  acc += mix(tint, mix(uHot, uArc, 0.3), 0.5) * exp(-abs(rel.y) / (1.8 * D)) * exp(-abs(rel.x) / ((520.0 + 700.0 * s) * D)) * exp(-t * 2.8) * 2.0;
  acc += tint * exp(-abs(rel.y) / (14.0 * D)) * exp(-abs(rel.x) / ((300.0 + 300.0 * s) * D)) * exp(-t * 3.5) * 0.6;
  // İki yana koşan ışık dalgası: şeridin tamamı drop'u duyar.
  float front = t * 1500.0 * D;
  acc += tint * exp(-pow((abs(rel.x) - front) / (46.0 * D), 2.0)) * exp(-abs(rel.y) / (36.0 * D)) * exp(-t * 1.1) * 1.6;
  return acc * uBurst + sparks(px, o, t, s);
}

// Fitil: gerilim boyunca çalma noktasından sıradaki drop'a uzanan, çıtırdayarak yanan ışık; ucu drop'ta
// büyür. Çalma noktası drop'a vardığında fitil biter, patlama başlar. a: çalma noktası, b: drop (piksel).
vec3 novaCollapse(vec2 px, vec2 b, vec3 tint);
// Patlamanın ışığı şeridin üstündeki başlık ve bilgi kartlarının bölgesinde kısılır (yazı okunur kalsın).
float heroDim(vec2 px) { return mix(1.0, 0.4, smoothstep(1.5, 2.6, trackV(px))); }
vec3 fuse(vec2 px, vec2 a, vec2 b, vec3 tint) {
  if (uTension < 0.01) return vec3(0.0);
  float k = pow(uTension, 1.3);
  vec3 seg = vec3(0.0);
  // Çizgi yalnızca drop öndeyken; drop geçildiyse (güvenli modda gerilim sönerken) yalnızca ucu kalır, söner.
  if (b.x > a.x) {
    vec2 ab = b - a;
    float L = max(length(ab), 1.0);
    vec2 n = ab / L;
    float along = clamp(dot(px - a, n), 0.0, L);
    float d = length(px - a - n * along);
    float crackle = uSafe > 0.5 ? 0.6 : 0.3 + 0.7 * pow(noise(vec2(along / (5.0 * uDpr) - uTime * 26.0, 1.0)), 3.0);
    float core = exp(-d / (1.0 * uDpr)) * crackle;
    float glow = exp(-d / (8.0 * uDpr)) * 0.4;
    seg = (mix(tint, uHot, 0.5) * core + tint * glow) * k * 1.5;
  }
  float tip = exp(-length(px - b) / ((3.0 + 7.0 * k) * uDpr)) * k * (uSafe > 0.5 ? 0.5 : 1.4);
  return seg + mix(tint, uHot, 0.6) * tip + novaCollapse(px, b, tint) * heroDim(px);
}

// Şimşek: drop'tan iki yana şerit boyunca koşan, dallanan, çakarak titreyen elektrik; gökyüzü bir an ağarır.
float boltY(float x, float seed, float t) {
  // Biçim her 45 ms'de değişir (şimşeğin titremesi).
  float f = floor(t * 22.0);
  return (noise(vec2(x / (46.0 * uDpr), seed + f * 1.7)) - 0.5) * 34.0 * uDpr +
         (noise(vec2(x / (9.0 * uDpr), seed * 3.1 + f)) - 0.5) * 9.0 * uDpr;
}
vec3 lightning(vec2 px, vec2 o, vec3 tint) {
  if (uBurst < 0.003) return vec3(0.0);
  float t = uBurstAge;
  float s = uBurstStrong;
  float D = uDpr;
  vec2 rel = px - o;
  vec3 hot = mix(uHot, uArc, 0.3);
  vec3 arc = mix(uArc, tint, 0.35);
  float strobe = step(0.35, hash11(floor(t * 22.0) + 3.0)) * 0.7 + 0.3;
  float life = exp(-t * (2.2 - 0.6 * s));
  vec3 acc = vec3(0.0);
  float front = t * (2600.0 + 1200.0 * s) * D;
  float ahead = smoothstep(front, front - 40.0 * D, abs(rel.x));
  // İki ana şimşek, iki yana.
  for (int k = 0; k < 2; k++) {
    float fk = float(k);
    float dy = abs(rel.y - boltY(px.x, 11.0 + fk * 5.0, t + fk * 0.013) - fk * 6.0 * D);
    float core = exp(-dy / (0.9 * D)) * 1.6 + exp(-dy / (5.0 * D)) * 0.5 + exp(-dy / (22.0 * D)) * 0.18;
    acc += mix(arc, hot, 0.6) * core * ahead * (1.0 - 0.35 * fk);
  }
  // Dallar: ana şimşekten yukarı ve aşağı çatallanan kısa şimşekler.
  for (int k = 0; k < 10; k++) {
    float fk = float(k);
    float bx = o.x + (hash11(fk * 4.7 + 1.0) - 0.5) * 2.0 * (500.0 + 900.0 * s) * D;
    if (abs(bx - o.x) > front) continue;
    float dir = hash11(fk * 2.3) < 0.7 ? 1.0 : -1.0;
    float len = (50.0 + 140.0 * hash11(fk * 9.1)) * D * (0.7 + 0.5 * s);
    float along = (px.y - o.y) * dir;
    if (along < 0.0 || along > len) continue;
    float lean = (hash11(fk * 5.3) - 0.5) * 0.9;
    float xb = bx + along * lean + (noise(vec2(along / (14.0 * D), fk * 7.0 + floor(t * 22.0))) - 0.5) * 22.0 * D;
    float dx = abs(px.x - xb);
    float taper = 1.0 - along / len;
    acc += mix(arc, hot, 0.5) * (exp(-dx / (0.8 * D)) * 1.2 + exp(-dx / (7.0 * D)) * 0.35) * taper;
  }
  // Çakma: bütün tuval kısa süre mavimsi beyaza ağarır; çıkış noktasında kor.
  acc += hot * exp(-t * 9.0) * 0.35 * strobe;
  acc += hot * exp(-length(rel) / ((26.0 + 30.0 * s) * D)) * exp(-t * 4.0) * 2.4;
  return acc * life * strobe * uBurst * 1.3 + sparks(px, o, t, s) * 0.7;
}

// Süpernova: drop'tan önceki son 0,18 sn'de ışık drop'a çöker (halka daralır, çevre kararır; bkz.
// novaCollapse), drop anında beyaz bir küre patlar; dışa savrulan parça halkası ve yavaşça genişleyen renkli
// bulutsu kalır.
const float NOVA_COLLAPSE = 0.18;
vec3 novaCollapse(vec2 px, vec2 b, vec3 tint) {
  if (uBurstKind < 1.5 || uDropIn > NOVA_COLLAPSE || uSafe > 0.5) return vec3(0.0);
  float k = 1.0 - uDropIn / NOVA_COLLAPSE;
  float s = uDropInStrong;
  float D = uDpr;
  vec2 rel = px - b;
  float r = length(rel);
  vec3 hot = uHot;
  vec3 acc = vec3(0.0);
  float R = (1.0 - k * k) * (260.0 + 160.0 * s) * D;
  acc += mix(tint, hot, 0.4) * exp(-pow((r - R) / ((3.0 + 8.0 * (1.0 - k)) * D), 2.0)) * (0.8 + k);
  acc += hot * exp(-r / ((4.0 + 10.0 * k) * D)) * (0.5 + 2.5 * k * k);
  // İçe çekilen ışık çizgileri.
  float ang = atan(rel.y, rel.x);
  float streaks = pow(noise(vec2(ang * 30.0, 5.0)), 4.0);
  acc += tint * streaks * smoothstep(R + 80.0 * D, R, r) * smoothstep(0.0, R, r) * k * 0.9;
  return acc;
}
vec3 supernova(vec2 px, vec2 o, vec3 tint) {
  if (uBurst < 0.003) return vec3(0.0);
  float t = uBurstAge;
  float s = uBurstStrong;
  float D = uDpr;
  vec2 rel = px - o;
  float r = length(rel);
  vec3 hot = uHot;
  vec3 acc = vec3(0.0);
  float e = t;
  // Beyaz küre: hızla büyür, söner.
  float R = e * (900.0 + 500.0 * s) * D;
  // Kabuk: parlak kenarlı, içi saydamlaşan küre (düz bir sis değil).
  float rim = exp(-pow((r - R * 0.86) / (R * 0.12 + 4.0 * D), 2.0));
  float inner = smoothstep(R, 0.0, r);
  acc += mix(hot, tint, 0.25) * (rim * 1.6 + inner * inner * 0.35) * exp(-e * 4.0);
  acc += hot * exp(-r / ((50.0 + 60.0 * s) * D)) * exp(-e * 4.0) * 3.0;
  // Parça halkası: kutupsal hücrelerde savrulan ışık kırıntıları.
  float ang = atan(rel.y, rel.x);
  float cells = 90.0;
  float id = floor((ang / (2.0 * PI) + 0.5) * cells);
  float h = hash11(id * 1.37 + 4.0);
  float shell = e * (420.0 + 360.0 * h) * D * (0.8 + 0.4 * s);
  float da = (fract((ang / (2.0 * PI) + 0.5) * cells) - 0.5) * r * (2.0 * PI / cells);
  float debris = exp(-abs(r - shell) / (2.2 * D)) * exp(-abs(da) / (1.6 * D)) * step(0.35, h);
  acc += mix(tint, hot, 0.5 + 0.5 * h) * debris * exp(-e * 1.6) * 2.2;
  // Şok halkası (ince, beyaz) ve geride kalan renkli bulutsu.
  float ring = exp(-pow((r - R * 1.25) / ((2.0 + 6.0 * e) * D), 2.0)) * exp(-e * 2.0);
  acc += mix(hot, tint, 0.3) * ring * 1.3;
  float neb = fbm(vec2(ang * 2.0, r / (60.0 * D) - e * 0.8));
  float cloud = smoothstep(R * 0.9 + 60.0 * D, R * 0.2, r) * exp(-r / ((200.0 + 160.0 * s) * D));
  acc += saturateColor(mix(tint, palHigh(uBurstX), 0.5), 1.4) * neb * neb * cloud * exp(-e * 0.7) * 2.8;
  return acc * uBurst + sparks(px, o, e, s) * 0.8;
}

vec3 burstFx(vec2 px, vec2 o, vec3 tint) {
  vec3 c = uBurstKind > 1.5 ? supernova(px, o, tint) : uBurstKind > 0.5 ? lightning(px, o, tint) : lightBurst(px, o, tint);
  return c * heroDim(px);
}

// Patlamanın şeride etkisi (çarpan): ışık patlamasında kısa ağarma, şimşekte çakan titreme, süpernovada
// önce çevrenin kararması (çöküş) sonra ağarma.
float burstLift() {
  // Süpernovanın çöküşü: drop'tan hemen önce şerit kararır (ışık drop'a çekilir).
  if (uBurstKind > 1.5 && uSafe < 0.5 && uDropIn < NOVA_COLLAPSE) return 1.0 - 0.65 * (1.0 - uDropIn / NOVA_COLLAPSE);
  if (uBurst < 0.003) return 1.0;
  float t = uBurstAge;
  if (uBurstKind > 1.5) return 1.0 + 1.8 * uBurst * exp(-t * 4.0);
  if (uBurstKind > 0.5) {
    float strobe = step(0.35, hash11(floor(t * 22.0) + 3.0));
    return 1.0 + 1.3 * uBurst * strobe * exp(-t * 3.0);
  }
  return 1.0 + 1.4 * uBurst * exp(-t * 5.0);
}

// Çalma çizgisi: ince ışık sütunu ve geniş hâle; v0..v1 arası.
vec3 headBeam(vec2 px, float v, float v0, float v1, vec3 tint) {
  float dx = px.x - (uTrack.x + uHead * uTrack.z);
  float inside = smoothstep(v0 - 0.08, v0, v) * smoothstep(v1 + 0.25, v1, v);
  float core = exp(-pow(dx / (0.9 * uDpr), 2.0));
  float halo = exp(-abs(dx) / (12.0 * uDpr));
  return (uHot * core * 0.9 + tint * halo * 0.28) * inside;
}
`;

/* -------------------------------- D: neon ışık -------------------------------- */

const NEON = /* glsl */ `
float curveV(float u) {
  float e = energy(u);
  return 0.16 + 0.74 * e;
}

void main() {
  // Şeridin çok üstünde, patlama yokken hiçbir şey çizilmez (ekran kartı boşuna çalışmasın).
  if ((gl_FragCoord.y - uTrack.y) / uTrack.w > 1.7 && uBurst < 0.003) { outColor = vec4(0.0); return; }
  vec2 px = gl_FragCoord.xy;
  float u = trackU(px);
  float v = trackV(px);
  float S = uTrack.w;
  float W = uTrack.z;
  float past = pastMask(u);
  float fade = edgeFade(u);
  float nearHead = exp(-max(uHead - u, 0.0) * W / (260.0 * uDpr)) * past;
  vec3 col = vec3(0.0);

  // Enerji eğrisi: neon tüp (çekirdek + iki katlı hâle) ve altında cam dolgu.
  float du = 1.5 / W;
  float y = curveV(u) + uWobble * 0.035 * sin(u * 90.0 - uTime * 7.0) * nearHead;
  float slope = (curveV(u + du) - curveV(u - du)) * S / (2.0 * du * W);
  float d = abs(v - y) * S / sqrt(1.0 + slope * slope);
  vec3 tube = saturateColor(mix(palLow(u), palHigh(u), 0.3), 1.35);
  vec3 dim = uCool;
  vec3 c = mix(dim, tube, past);
  float core = exp(-pow(d / (1.15 * uDpr), 2.0));
  float glow = exp(-d / (5.0 * uDpr)) * 0.6 + exp(-d / (20.0 * uDpr)) * 0.26;
  // Geçmişte çalma noktasına doğru akan ışık paketleri.
  float flow = pow(0.5 + 0.5 * sin(u * W / uDpr * 0.055 - uTime * (uSafe > 0.5 ? 1.5 : 5.0)), 10.0);
  float lit = mix(0.2, 1.0, past) * (1.0 + 0.9 * uPulse * nearHead) + flow * past * (uSafe > 0.5 ? 0.12 : 0.55);
  col += (mix(c, uHot, 0.7 * past) * core * 1.5 + c * glow) * lit;
  float under = step(0.16, v) * step(v, y);
  col += c * under * pow(clamp((v - 0.16) / max(y - 0.16, 0.01), 0.0, 1.0), 2.2) * mix(0.03, 0.16, past);

  // Taban çizgisi, bölüm sınırları ve ıslak zemin yansıması.
  float base = abs(v - 0.16) * S;
  col += c * exp(-base / (0.8 * uDpr)) * mix(0.18, 0.45, past);
  for (int i = 0; i < 32; i++) {
    if (i >= uCutCount) break;
    float dx = abs(u - uCuts[i]) * W;
    float tick = exp(-dx / (0.8 * uDpr)) * step(0.08, v) * step(v, 0.24);
    col += mix(dim, palLow(uCuts[i] + 0.002), past) * tick * 0.9;
  }
  if (v < 0.16) {
    float ry = 0.16 - (y - 0.16) * 0.32;
    float rd = abs(v - ry) * S;
    float refl = (exp(-rd / (2.5 * uDpr)) * 0.35 + exp(-rd / (9.0 * uDpr)) * 0.12) * smoothstep(-0.05, 0.16, v);
    col += c * refl * lit * 0.8;
  }

  // Droplar: tabandan eğriye neon direk, tepede küre; güçlüsünde halka ve yatay ışık çizgisi.
  int next = tensionDrop();
  for (int i = 0; i < 24; i++) {
    if (i >= uDropCount) break;
    vec4 dr = uDrops[i];
    float strong = step(0.9, dr.y);
    float dx = (u - dr.x) * W;
    float yd = curveV(dr.x);
    float played = playedDrop(dr.x);
    float boost = mix(0.75, 1.15, played);
    if (i == next) {
      float beat = uSafe > 0.5 ? 1.0 : 0.6 + 0.4 * sin(uTime * (6.0 + 16.0 * uTension));
      boost *= 1.0 + 1.6 * uTension * beat;
    }
    vec3 dc = dropColor(strong);
    float pole = exp(-pow(dx / (0.9 * uDpr), 2.0)) * smoothstep(0.1, 0.16, v) * smoothstep(yd + 0.18 + 0.2 * strong, yd, v);
    float poleGlow = exp(-abs(dx) / (7.0 * uDpr)) * smoothstep(0.1, 0.16, v) * smoothstep(yd + 0.3, yd, v);
    float r = length(vec2(dx, (v - yd) * S));
    float orb = exp(-r / ((2.2 + 1.6 * strong) * uDpr)) * (1.2 + 0.8 * strong);
    float halo = exp(-r / (16.0 * uDpr)) * (0.25 + 0.3 * strong);
    float ring = strong * exp(-pow((r - 8.0 * uDpr) / (1.1 * uDpr), 2.0)) * 0.7;
    float streak = strong * exp(-abs(v - yd) * S / (1.2 * uDpr)) * exp(-abs(dx) / (70.0 * uDpr)) * 0.5;
    col += (uHot * (pole * 0.8 + orb * 0.6) + dc * (poleGlow * 0.5 + orb + halo + ring + streak)) * boost;
  }

  if (next >= 0) {
    float nx = uDrops[next].x;
    vec2 a = vec2(uTrack.x + uHead * W, uTrack.y + curveV(uHead) * S);
    vec2 b = vec2(uTrack.x + nx * W, uTrack.y + curveV(nx) * S);
    col += fuse(px, a, b, dropColor(step(0.9, uDrops[next].y)));
  }

  // Çalma noktası: tepede parlama, boydan ışık sütunu.
  float hx = (u - uHead) * W;
  float hy = curveV(uHead);
  float hr = length(vec2(hx, (v - hy) * S));
  vec3 ht = saturateColor(mix(palLow(uHead), palHigh(uHead), 0.4), 1.4);
  col += headBeam(px, v, 0.06, 1.05, ht);
  col += (uHot * exp(-hr / (2.5 * uDpr)) * 1.6 + ht * exp(-hr / (14.0 * uDpr)) * (0.7 + 0.6 * uPulse));
  col += ht * exp(-abs(v - hy) * S / (1.0 * uDpr)) * exp(-abs(hx) / (90.0 * uDpr)) * 0.45;

  // Drop patlaması: şok halkası, şerit boyunca ışık dalgası ve kıvılcımlar.
  if (uBurst > 0.003) {
    vec2 o = vec2(uTrack.x + uBurstX * W, uTrack.y + curveV(uBurstX) * S);
    float r = length(px - o);
    // Neon tüp boyunca koşan ışık: eğri drop'tan iki yana tutuşur.
    float sweep = exp(-pow((abs(px.x - o.x) - uBurstAge * 1500.0 * uDpr) / (60.0 * uDpr), 2.0)) * exp(-d / (5.0 * uDpr));
    col += uHot * sweep * 2.2 * uBurst;
    col += burstFx(px, o, dropColor(uBurstStrong));
  }

  col *= uGlow * fade * topFade(v) * burstLift();
  col = tonemap(col);
  float a = clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0);
  outColor = vec4(col, a);
}
`;

/* ----------------------------- E: canlı dalga, 3B ----------------------------- */

const WAVE3D = /* glsl */ `
const int LAYERS = 16;

void main() {
  // Şeridin çok üstünde, patlama yokken hiçbir şey çizilmez (ekran kartı boşuna çalışmasın).
  if ((gl_FragCoord.y - uTrack.y) / uTrack.w > 2.0 && uBurst < 0.003) { outColor = vec4(0.0); return; }
  vec2 px = gl_FragCoord.xy;
  float u = trackU(px);
  float v = trackV(px);
  float S = uTrack.w;
  float W = uTrack.z;
  vec3 col = vec3(0.0);
  vec3 fogColor = uCool * 0.82;
  float hit = 0.0;
  // Önden arkaya: piksel, tepesi kendisinin üstünde olan ilk katmanın yüzeyidir.
  for (int k = 0; k < LAYERS; k++) {
    float fk = float(k);
    float xw = u + fk * 0.0035;
    if (xw < -0.02 || xw > 1.02) continue;
    float baseV = 0.08 + fk * 0.052;
    vec4 et = energyTex(xw);
    float depth = fk / float(LAYERS - 1);
    float e = mix(et.r, et.b, smoothstep(0.0, 0.6, depth));
    float played = clamp((uHead - xw) * W / (2.0 * uDpr) + 0.5, 0.0, 1.0);
    float swell = 0.03 * sin(xw * 46.0 + fk * 0.9 - uTime * 1.6) + 0.05 * (noise(vec2(xw * 18.0, fk * 0.7 + uTime * 0.25)) - 0.5);
    float rise = mix(0.8, 1.22 + 0.12 * uWobble, played);
    float peak = et.g * (0.55 - depth * 0.35);
    // Patlamada katmanlar dalga dalga kabarır.
    float ripple = 0.0;
    if (uBurst > 0.003) {
      float dist = length(vec2((xw - uBurstX) * 30.0, fk * 0.45));
      ripple = uBurst * 0.28 * sin(dist * 2.6 - uBurstAge * 11.0) * exp(-dist * 0.35);
    }
    float h = (0.06 + 0.7 * e * rise + peak + swell * (1.0 - depth * 0.5) + ripple) * (1.0 - depth * 0.35);
    float top = baseV + max(h, 0.0);
    float fog = exp(-fk * 0.17);
    vec3 lineC = saturateColor(mix(palLow(xw), palHigh(xw), depth * 0.7), 1.3);
    lineC = mix(mix(fogColor * 0.7, lineC, played), fogColor, (1.0 - fog) * 0.6);
    float lit = mix(0.28, 1.25, played) * fog * (1.0 + 0.5 * uPulse * played * exp(-max(uHead - xw, 0.0) * W / (220.0 * uDpr)));
    if (uBurst > 0.003) lit *= 1.0 + 1.6 * uBurst * exp(-abs(xw - uBurstX) * 12.0 - fk * 0.15);
    float dTop = (v - top) * S;
    if (v < top) {
      // Yüzey: üst kenarda ışık çizgisi, aşağı doğru kararan dolgu, çalma çizgisinin ışık düzlemi.
      float edge = exp(-(-dTop) / (1.1 * uDpr));
      float fill = mix(0.02, 0.10, played) * fog * smoothstep(baseV - 0.05, top, v);
      col += lineC * (edge * 1.4 * lit + fill);
      col += uHot * edge * 0.5 * lit * played;
      float sheet = exp(-abs(xw - uHead) * W / (1.4 * uDpr)) * smoothstep(baseV - 0.02, top, v);
      col += mix(uHot, uArc, 0.15) * sheet * 0.9 * fog;
      hit = 1.0;
      break;
    }
    // Tepe çizgisinin üstündeki hâle (havadaki ışık).
    col += lineC * exp(-dTop / (4.0 * uDpr)) * 0.35 * lit;
    col += lineC * exp(-dTop / (18.0 * uDpr)) * 0.06 * lit;
  }
  // Ufukta sis şeridi.
  float horizon = 0.08 + float(LAYERS - 1) * 0.052;
  col += fogColor * exp(-abs(v - horizon - 0.05) * S / (10.0 * uDpr)) * 0.12 * (1.0 - hit);

  // Droplar: ön katmanın tepesinde ışık direği ve yıldız.
  int next = tensionDrop();
  for (int i = 0; i < 24; i++) {
    if (i >= uDropCount) break;
    vec4 dr = uDrops[i];
    float strong = step(0.9, dr.y);
    vec4 et = energyTex(dr.x);
    float played = playedDrop(dr.x);
    float top = 0.08 + 0.06 + 0.7 * et.r * mix(0.8, 1.22, played) + et.g * 0.55;
    float dx = (u - dr.x) * W;
    float dv = (v - top) * S;
    float tall = (0.5 + 0.5 * strong) * S;
    float column = exp(-pow(dx / ((0.9 + 0.6 * strong) * uDpr), 2.0)) * step(0.0, dv) * exp(-dv / tall);
    float columnGlow = exp(-abs(dx) / (9.0 * uDpr)) * step(0.0, dv) * exp(-dv / (tall * 0.6)) * 0.35;
    float r = length(vec2(dx, dv));
    float star = exp(-r / ((1.8 + 1.4 * strong) * uDpr)) * 1.5;
    float spikes = (exp(-abs(dx) / (0.7 * uDpr)) * exp(-abs(dv) / ((8.0 + 10.0 * strong) * uDpr)) +
                    exp(-abs(dv) / (0.7 * uDpr)) * exp(-abs(dx) / ((8.0 + 10.0 * strong) * uDpr))) * (0.5 + 0.5 * strong);
    float boost = mix(0.7, 1.1, played);
    if (i == next) boost *= 1.0 + 1.5 * uTension * (uSafe > 0.5 ? 1.0 : 0.6 + 0.4 * sin(uTime * (5.0 + 14.0 * uTension)));
    vec3 dc = dropColor(strong);
    col += (dc * (column + columnGlow) + mix(dc, uHot, 0.6) * (star + spikes)) * boost;
  }
  if (next >= 0) {
    float nx = uDrops[next].x;
    vec4 ea = energyTex(uHead);
    vec4 eb = energyTex(nx);
    vec2 a = vec2(uTrack.x + uHead * W, uTrack.y + (0.14 + 0.7 * ea.r * 1.22 + ea.g * 0.55) * S);
    vec2 b = vec2(uTrack.x + nx * W, uTrack.y + (0.14 + 0.7 * eb.r * 0.8 + eb.g * 0.55) * S);
    col += fuse(px, a, b, dropColor(step(0.9, uDrops[next].y)));
  }
  // Patlama: ön katmandan kıvılcımlar.
  if (uBurst > 0.003) {
    vec4 et = energyTex(uBurstX);
    vec2 o = vec2(uTrack.x + uBurstX * W, uTrack.y + (0.14 + 0.7 * et.r * 1.22 + et.g * 0.55) * S);
    col += burstFx(px, o, dropColor(uBurstStrong));
  }
  col *= uGlow * edgeFade(u) * topFade(v) * burstLift();
  col = tonemap(col);
  float a = clamp(max(col.r, max(col.g, col.b)) + 0.25 * hit * 0.0, 0.0, 1.0);
  outColor = vec4(col, a);
}
`;

/* ------------------------------ F: yıldız tozu ------------------------------ */

const STARDUST = /* glsl */ `
float curveV(float u) { return 0.12 + 0.8 * energy(u); }

// Bir toz katmanı: hücre başına bir parçacık; enerji zarfının altında yoğun, üstünde seyrek.
vec3 dust(vec2 px, float cell, float speed, float size, float bright, float seed) {
  vec3 acc = vec3(0.0);
  float S = uTrack.w;
  float W = uTrack.z;
  float flowSpeed = speed * (1.0 + 2.5 * uTension);
  vec2 q = px - vec2(uTime * flowSpeed * uDpr, 0.0);
  // Patlamanın şok dalgası tozu dışa iter.
  if (uBurst > 0.003) {
    vec2 o = vec2(uTrack.x + uBurstX * W, uTrack.y + curveV(uBurstX) * S);
    vec2 rel = px - o;
    float r = length(rel) + 1e-3;
    float R = uBurstAge * 320.0 * uDpr;
    q -= rel / r * exp(-pow((r - R) / (30.0 * uDpr), 2.0)) * 10.0 * uDpr * uBurst;
  }
  // Parçacık kendi hücresinden en çok yarım hücre taşar: en yakın köşenin çevresindeki 2×2 hücre yeter.
  vec2 cellId = floor(q / cell - 0.5);
  for (int j = 0; j <= 1; j++) {
    for (int i = 0; i <= 1; i++) {
      vec2 id = cellId + vec2(float(i), float(j));
      vec2 h = hash22(id + seed);
      float h3 = hash21(id * 1.7 + seed + 3.1);
      vec2 wander = vec2(sin(uTime * 0.7 + h.x * 6.28), cos(uTime * 0.55 + h.y * 6.28)) * 0.25 * cell;
      vec2 p = (id + 0.2 + 0.6 * h) * cell + wander;
      vec2 sp = p + vec2(uTime * flowSpeed * uDpr, 0.0);
      float u = (sp.x - uTrack.x) / W;
      float v = (sp.y - uTrack.y) / S;
      float env = curveV(u);
      float inside = smoothstep(env + 0.12, env - 0.05, v) * smoothstep(0.02, 0.12, v);
      float halo = exp(-abs(v - env) * S / (6.0 * uDpr)) * 0.8;
      float presence = max(inside * step(h3, 0.55 + 0.45 * energy(u)), halo * step(h3, 0.35));
      if (presence < 0.01) continue;
      float past = pastMask(u);
      float r = length(q - p);
      float tw = uSafe > 0.5 ? 0.85 : 0.55 + 0.45 * sin(uTime * (2.0 + 4.0 * h.y) + h.x * 30.0);
      float s = exp(-r / (size * uDpr)) * presence * tw;
      vec3 warm = saturateColor(mix(palLow(u), palHigh(u), h3), 1.25);
      vec3 cool = uCool * 1.12;
      vec3 c = mix(cool * 0.35, mix(warm, uHot, 0.35 * h.x), past);
      acc += c * s * bright * (1.0 + 0.8 * uPulse * past * exp(-max(uHead - u, 0.0) * W / (200.0 * uDpr)));
    }
  }
  return acc;
}

void main() {
  // Şeridin çok üstünde, patlama yokken hiçbir şey çizilmez (ekran kartı boşuna çalışmasın).
  if ((gl_FragCoord.y - uTrack.y) / uTrack.w > 1.8 && uBurst < 0.003) { outColor = vec4(0.0); return; }
  vec2 px = gl_FragCoord.xy;
  float u = trackU(px);
  float v = trackV(px);
  float S = uTrack.w;
  float W = uTrack.z;
  float past = pastMask(u);
  vec3 col = vec3(0.0);

  // Bulutsu: eğri boyunca akan renkli gaz.
  float y = curveV(u);
  float neb = fbm(vec2(u * W / uDpr * 0.012 - uTime * 0.05, v * 2.2 + uTime * 0.03));
  float band = exp(-abs(v - y + 0.08) * S / (14.0 * uDpr)) + 0.35 * step(v, y) * smoothstep(0.0, y, v);
  vec3 nebC = saturateColor(mix(palLow(u), palHigh(u), neb), 1.2);
  col += nebC * band * neb * neb * mix(0.04, 0.34, past);

  // İki katman toz: uzak ince, yakın iri.
  col += dust(px, 5.0 * uDpr, 6.0, 0.55, 0.9, 0.0);
  col += dust(px, 12.0 * uDpr, 16.0, 1.0, 1.25, 17.0);

  // Çalma noktasında toplanan ışık: parlayan çekirdek ve dönen toz halkası.
  vec2 hp = vec2(uTrack.x + uHead * W, uTrack.y + y);
  hp.y = uTrack.y + curveV(uHead) * S;
  vec2 rel = px - hp;
  float hr = length(rel);
  vec3 ht = saturateColor(mix(palLow(uHead), palHigh(uHead), 0.5), 1.3);
  float swirl = fbm(vec2(atan(rel.y, rel.x) * 2.0 + uTime * 0.8, hr / (9.0 * uDpr) - uTime * 0.6));
  col += ht * exp(-hr / (26.0 * uDpr)) * swirl * (0.9 + 0.8 * uPulse);
  col += uHot * exp(-hr / (2.4 * uDpr)) * 1.5;
  col += headBeam(px, v, 0.02, 1.0, ht) * 0.7;

  // Droplar: çapraz ışınlı büyük yıldızlar.
  int next = tensionDrop();
  for (int i = 0; i < 24; i++) {
    if (i >= uDropCount) break;
    vec4 dr = uDrops[i];
    float strong = step(0.9, dr.y);
    float dx = (u - dr.x) * W;
    float dv = (v - curveV(dr.x) - 0.05) * S;
    float r = length(vec2(dx, dv));
    float len = (10.0 + 22.0 * strong) * uDpr;
    float spikes = exp(-abs(dx) / (0.7 * uDpr)) * exp(-abs(dv) / len) + exp(-abs(dv) / (0.7 * uDpr)) * exp(-abs(dx) / len);
    float diag = (exp(-abs(dx - dv) / (0.8 * uDpr)) + exp(-abs(dx + dv) / (0.8 * uDpr))) * exp(-r / (len * 0.4)) * 0.4;
    float core = exp(-r / ((1.6 + 1.6 * strong) * uDpr)) * 1.6;
    float halo = exp(-r / (18.0 * uDpr)) * (0.2 + 0.3 * strong);
    float played = playedDrop(dr.x);
    float boost = mix(0.7, 1.15, played);
    if (i == next) boost *= 1.0 + 1.6 * uTension * (uSafe > 0.5 ? 1.0 : 0.65 + 0.35 * sin(uTime * (4.0 + 14.0 * uTension)));
    vec3 dc = dropColor(strong);
    col += (mix(dc, uHot, 0.55) * (spikes + diag + core) + dc * halo) * boost;
  }
  if (next >= 0) {
    float nx = uDrops[next].x;
    vec2 a = vec2(uTrack.x + uHead * W, uTrack.y + curveV(uHead) * S);
    vec2 b = vec2(uTrack.x + nx * W, uTrack.y + (curveV(nx) + 0.05) * S);
    col += fuse(px, a, b, dropColor(step(0.9, uDrops[next].y)));
  }
  // Patlama: yıldız tozu fışkırması.
  if (uBurst > 0.003) {
    vec2 o = vec2(uTrack.x + uBurstX * W, uTrack.y + (curveV(uBurstX) + 0.05) * S);
    col += burstFx(px, o, dropColor(uBurstStrong));
    col += sparks(px * vec2(-1.0, 1.0) + vec2(2.0 * o.x, 0.0), o, uBurstAge * 0.85, uBurstStrong) * 0.7;
  }
  col *= uGlow * edgeFade(u) * topFade(v) * burstLift();
  col = tonemap(col);
  float a = clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0);
  outColor = vec4(col, a);
}
`;

/* --------------------------------- G: aurora --------------------------------- */

const AURORA = /* glsl */ `
void main() {
  // Şeridin çok üstünde, patlama yokken hiçbir şey çizilmez (ekran kartı boşuna çalışmasın).
  if ((gl_FragCoord.y - uTrack.y) / uTrack.w > 2.7 && uBurst < 0.003) { outColor = vec4(0.0); return; }
  vec2 px = gl_FragCoord.xy;
  float u = trackU(px);
  float v = trackV(px);
  float S = uTrack.w;
  float W = uTrack.z;
  float past = pastMask(u);
  float t = uTime * (uSafe > 0.5 ? 0.6 : 1.0);
  int next = tensionDrop();
  float nextX = next >= 0 ? uDrops[next].x : -9.0;

  // Perde katlanır: yatay konum yavaşça dalgalanır.
  float fold = 0.010 * sin(u * 11.0 + t * 0.45) + 0.006 * (noise(vec2(u * 26.0, t * 0.2)) - 0.5);
  float uf = u + fold;
  vec4 et = energyTex(uf);
  float e = et.r;
  float height = 0.22 + 1.35 * e + 0.35 * et.g;
  float v0 = 0.1 + 0.018 * sin(u * 70.0 + t * 0.9);
  // Işınlar: dikey çizgili gürültü; drop yaklaşırken o yerde hızlanır.
  float near = exp(-abs(uf - nextX) * W / (120.0 * uDpr)) * uTension;
  float rays = pow(noise(vec2(uf * W / uDpr * 0.09, t * (0.25 + 1.5 * near))), 2.0) * 0.8 +
               noise(vec2(uf * W / uDpr * 0.025 + 3.0, t * 0.12)) * 0.55;
  float hgt = max(v - v0, 0.0);
  float vertical = exp(-hgt / (height * 0.5)) * smoothstep(v0 - 0.03, v0 + 0.05, v) * smoothstep(height + 0.35, height - 0.15, hgt);
  vec3 c = mix(palLow(uf), palHigh(uf), smoothstep(0.0, height, hgt));
  c = saturateColor(c, 1.3);
  vec3 ghost = uCool * 0.92;
  float awake = exp(-max(uHead - u, 0.0) * W / (110.0 * uDpr)) * past;
  float flow = pow(0.5 + 0.5 * sin(u * W / uDpr * 0.03 - t * 3.0), 4.0) * 0.35 * past * (uSafe > 0.5 ? 0.3 : 1.0);
  float lit = mix(0.16, 1.0, past) * (1.0 + 0.9 * awake + 0.6 * uPulse * awake) + flow;
  vec3 curtain = mix(ghost * 0.6, c, past) * vertical * rays * lit;
  // Alt kenar: perdenin en parlak, ince çizgisi.
  float edge = exp(-abs(v - v0) * S / (1.3 * uDpr));
  vec3 col = curtain * 1.25 + mix(ghost * 0.5, mix(c, uHot, 0.4), past) * edge * (0.5 + 0.9 * awake) * (0.6 + 0.4 * rays);
  col += c * exp(-max(v0 - v, 0.0) * S / (4.0 * uDpr)) * step(v, v0) * 0.25 * past;

  // Droplar: perdeden yükselen ışık demeti (korona) ve tepede yıldız.
  for (int i = 0; i < 24; i++) {
    if (i >= uDropCount) break;
    vec4 dr = uDrops[i];
    float strong = step(0.9, dr.y);
    float dx = (u - dr.x) * W;
    float top = 0.22 + 1.35 * energy(dr.x) + 0.35 + 0.35 * strong;
    float hv = v - v0;
    float span = smoothstep(-0.02, 0.06, hv) * smoothstep(top + 0.1, top - 0.3, hv);
    float beam = (exp(-abs(dx) / ((2.0 + 2.5 * strong) * uDpr)) * (0.6 + 0.5 * strong) + exp(-abs(dx) / (16.0 * uDpr)) * (0.18 + 0.2 * strong)) * span;
    float r = length(vec2(dx, (hv - top) * S));
    float star = exp(-r / ((1.6 + 1.4 * strong) * uDpr)) * 1.4 +
      (exp(-abs(dx) / (0.7 * uDpr)) * exp(-abs(hv - top) * S / ((6.0 + 9.0 * strong) * uDpr)) +
       exp(-abs(hv - top) * S / (0.7 * uDpr)) * exp(-abs(dx) / ((6.0 + 9.0 * strong) * uDpr))) * 0.6;
    float played = playedDrop(dr.x);
    float boost = mix(0.65, 1.1, played);
    if (i == next) boost *= 1.0 + 1.5 * uTension * (uSafe > 0.5 ? 1.0 : 0.65 + 0.35 * sin(t * (4.0 + 12.0 * uTension)));
    vec3 dc = mix(palHigh(dr.x), dropColor(strong), 0.55);
    col += (dc * beam + mix(dc, uHot, 0.6) * star) * boost;
  }

  if (next >= 0) {
    vec2 a = vec2(uTrack.x + uHead * W, uTrack.y + (v0 + 0.25) * S);
    vec2 b = vec2(uTrack.x + nextX * W, uTrack.y + (v0 + 0.25) * S);
    col += fuse(px, a, b, mix(palHigh(nextX), dropColor(step(0.9, uDrops[next].y)), 0.6));
  }
  // Çalma çizgisi.
  vec3 ht = mix(palLow(uHead), uHot, 0.4);
  col += headBeam(px, v, 0.02, 1.15, ht) * 0.8;
  float hr = length(vec2((u - uHead) * W, (v - v0) * S));
  col += uHot * exp(-hr / (2.4 * uDpr)) * 1.4 + ht * exp(-hr / (16.0 * uDpr)) * 0.6;

  // Patlama: perde boyunca yayılan ışık dalgası, renk pembeye kayar.
  if (uBurst > 0.003) {
    float dx = abs(u - uBurstX) * W;
    float wave = exp(-pow((dx - uBurstAge * 700.0 * uDpr) / (50.0 * uDpr), 2.0));
    float surge = exp(-dx / (300.0 * uDpr)) * exp(-uBurstAge * 1.5);
    vec3 bc = mix(dropColor(uBurstStrong), palHigh(uBurstX), 0.3);
    col += bc * vertical * (wave * 1.6 + surge * 1.2) * uBurst * (0.6 + rays);
    vec2 o = vec2(uTrack.x + uBurstX * W, uTrack.y + (v0 + 0.25) * S);
    col += burstFx(px, o, bc);
  }
  col *= uGlow * edgeFade(u) * topFade(v) * burstLift();
  col = tonemap(col);
  float a = clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0);
  outColor = vec4(col, a);
}
`;

export const STRIP_SHADERS: Record<GlStripStyle, string> = {
  d: PRELUDE + NEON,
  e: PRELUDE + WAVE3D,
  f: PRELUDE + STARDUST,
  g: PRELUDE + AURORA,
};

/** Taslakların adları (ipucu ve belge). */
export const GL_STRIP_NAMES: Record<GlStripStyle, string> = {
  d: "Neon ışık",
  e: "Canlı dalga (3B)",
  f: "Yıldız tozu",
  g: "Aurora",
};
