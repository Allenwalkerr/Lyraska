import { SHADER_LEVEL_FLOOR, type ShaderSceneId } from "./shaderScene";

/**
 * Gölgelendirici sahnelerinin GLSL kaynakları. Her sahne yalnızca `vec3 scene(vec2 uv, vec2 p)`
 * yazar: ışığın rengi ve biçimi (arka plan rengi eklenmeden). Ortak gövde ([`fragmentSource`])
 * arka planı ekler, parlaklık çarpanını uygular, durgun titreme gürültüsüyle renk bantlaşmasını
 * önler ve sonucu sınırlar.
 *
 * Değişkenler: `uv` 0..1 ekran konumu, `p` ekranın ortasına göre konum (yükseklik = 1).
 * `uTime` akış saati (vuruşlarla hızlanır, gerilimde yavaşlar), `uTwinkle` kırpışma saati,
 * `uEnergy` bas/orta/tiz (yumuşak), `uTension` drop öncesi gerilim, `uBloom` drop açılımı,
 * `uRipple` son ölçü başından beri geçen saniye, `uLow`/`uHigh` bölüm temasının renkleri.
 *
 * Kural (tasarım): sahne parlaklığı doğrudan müziğe bağlamaz. Enerjiler biçimi
 * (dalga boyu, yoğunluk) en fazla birkaç yüzde değiştirir; parlaklık çarpanı ortak gövdededir.
 * Ekranın büyük bir alanını kaplayan yüksek karşıtlıklı, yinelenen desen (halka, şerit) akmaz:
 * parlama penceresinde ortalama parlaklık sabit kalsın diye desenler ince ve düzensizdir.
 */

const PRELUDE = `#version 300 es
precision highp float;
uniform vec2 uResolution;
uniform float uTime;
uniform float uTwinkle;
uniform vec3 uEnergy;
uniform float uLevel;
uniform float uTension;
uniform float uBloom;
uniform float uRipple;
uniform vec3 uLow;
uniform vec3 uHigh;
uniform vec3 uBack;
out vec4 outColor;

const float PI = 3.14159265;

float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.103, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}

float hash13(vec3 p3) {
  p3 = fract(p3 * 0.1031);
  p3 += dot(p3, p3.zyx + 31.32);
  return fract((p3.x + p3.y) * p3.z);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash12(i), hash12(i + vec2(1.0, 0.0)), u.x),
             mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x), u.y);
}

float noise3(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  vec3 u = f * f * (3.0 - 2.0 * f);
  float a = mix(hash13(i), hash13(i + vec3(1.0, 0.0, 0.0)), u.x);
  float b = mix(hash13(i + vec3(0.0, 1.0, 0.0)), hash13(i + vec3(1.0, 1.0, 0.0)), u.x);
  float c = mix(hash13(i + vec3(0.0, 0.0, 1.0)), hash13(i + vec3(1.0, 0.0, 1.0)), u.x);
  float d = mix(hash13(i + vec3(0.0, 1.0, 1.0)), hash13(i + vec3(1.0, 1.0, 1.0)), u.x);
  return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

mat2 rot(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat2(c, -s, s, c);
}

/** Beş katmanlı gürültü (0..1); her katman döndürülür ki ızgara görünmesin. */
float fbm(vec2 p) {
  float sum = 0.0;
  float amp = 0.5;
  mat2 m = rot(0.5);
  for (int i = 0; i < 5; i++) {
    sum += amp * noise(p);
    p = m * p * 2.02 + 17.1;
    amp *= 0.5;
  }
  return sum / 0.96875;
}

float fbm3(vec3 p) {
  float sum = 0.0;
  float amp = 0.5;
  for (int i = 0; i < 4; i++) {
    sum += amp * noise3(p);
    p = p * 2.03 + 11.7;
    amp *= 0.5;
  }
  return sum / 0.9375;
}

/** Gökte seyrek, kırpışan yıldızlar (0..1). */
float stars(vec2 p, float scale) {
  vec2 g = p * scale;
  vec2 cell = floor(g);
  float h = hash12(cell);
  vec2 at = hash22(cell + 7.0) * 0.6 + 0.2;
  float d = length(fract(g) - at);
  float twinkle = 0.75 + 0.25 * sin(uTwinkle * (1.5 + 2.0 * h) + h * 60.0);
  return step(0.965, h) * smoothstep(0.09, 0.0, d) * twinkle * (0.4 + 0.6 * fract(h * 37.0));
}
`;

const SCENES: Record<ShaderSceneId, string> = {
  // Alan bükmeli gürültüden renkli toz bulutları; gerilimde bulutsu içine çekilir, açılımda
  // genişler. Bulut seyrek yerlerde yıldızları gösterir.
  nebula: `
vec3 scene(vec2 uv, vec2 p) {
  float zoom = 1.5 + 0.35 * uTension - 0.3 * uBloom;
  vec2 q = rot(uTime * 0.015) * p * zoom;
  float t = uTime * 0.045;
  vec2 warp = vec2(fbm(q * 1.3 + vec2(t, -t * 0.7)), fbm(q * 1.3 + vec2(5.2 - t * 0.6, 1.3 + t)));
  float n = fbm(q * 1.7 + 2.4 * warp + vec2(0.0, t * 0.5));
  float dust = smoothstep(0.38, 0.92, n);
  vec3 tint = mix(uLow, uHigh, clamp(warp.x * 1.6 - 0.3, 0.0, 1.0));
  vec3 col = tint * dust * (0.34 + 0.06 * uEnergy.y);
  col += mix(tint, vec3(1.0), 0.45) * 0.2 * pow(dust, 3.0) * (0.85 + 0.15 * uEnergy.z);
  col += uHigh * 0.035 * (1.0 - dust) * n;
  col += vec3(0.8, 0.85, 1.0) * stars(p + 3.0, 90.0) * (1.0 - dust);
  return col;
}`,

  // Işık çizgilerinden bir tünel: üç boyutlu gürültü açı ve derinlikte örneklenir (dikişsiz).
  // Merkez uzaktır ve sisli; çizgiler kenara doğru yaklaşır. Halka yok: ışık düzensiz çizgilerde.
  tunnel: `
vec3 scene(vec2 uv, vec2 p) {
  float r = length(p) * (1.0 + 0.04 * uEnergy.x);
  float a = atan(p.y, p.x) + uTime * 0.03;
  float depth = 0.3 / max(r, 0.03);
  float z = depth + uTime * 0.55;
  vec3 at = vec3(cos(a) * 1.6, sin(a) * 1.6, z * 0.45);
  float n = fbm3(at);
  float streak = smoothstep(0.5, 0.9, n);
  float fine = smoothstep(0.62, 0.95, noise3(vec3(cos(a) * 9.0, sin(a) * 9.0, z * 1.4)));
  float near = smoothstep(0.02, 0.4, r) * exp(-r * 0.6);
  vec3 tint = mix(uLow, uHigh, 0.5 + 0.5 * sin(a * 2.0 + depth * 0.2));
  vec3 col = tint * (0.7 * streak + 0.35 * fine + 0.05) * near;
  col += mix(uHigh, vec3(1.0), 0.3) * 0.16 * exp(-r * 6.0) * (1.0 - 0.4 * uTension);
  return col;
}`,

  // Altı aynalı kaleydoskop: dilim aynalanır, içindeki desen akan bükmeli gürültüdür. Desen yavaş
  // döner; ölçü başında merkezden kenara hafif bir dalga geçer (yalnızca biçim).
  kaleido: `
vec3 scene(vec2 uv, vec2 p) {
  float r = length(p);
  float a = atan(p.y, p.x) + uTime * 0.025;
  float sector = PI / 3.0;
  a = mod(a, sector);
  a = abs(a - sector * 0.5);
  float wave = 0.03 * exp(-uRipple * 1.5) * sin(r * 14.0 - uRipple * 6.0);
  vec2 q = (r + wave) * vec2(cos(a), sin(a)) * (2.2 + 0.4 * uTension - 0.3 * uBloom);
  float t = uTime * 0.06;
  vec2 warp = vec2(fbm(q + vec2(t, 0.0)), fbm(q + vec2(3.1, -t)));
  float n = fbm(q * 1.4 + 1.8 * warp);
  float lines = smoothstep(0.08, 0.0, abs(n - 0.55)) * (0.6 + 0.2 * uEnergy.z);
  vec3 tint = mix(uLow, uHigh, clamp(warp.y * 1.5 - 0.25, 0.0, 1.0));
  vec3 col = tint * (0.05 + 0.3 * smoothstep(0.3, 0.85, n) + 0.45 * lines);
  col *= smoothstep(1.1, 0.3, r);
  col += mix(uHigh, vec3(1.0), 0.3) * 0.14 * exp(-r * 6.0);
  return col;
}`,

  // Altı ışık şeridi: alttakiler bası, ortadakiler ortayı, üsttekiler tizi izler (dalga boyu,
  // parlaklık değil). Gerilimde şeritler birbirine yaklaşır, açılımda dalgalar büyür.
  ribbons: `
vec3 scene(vec2 uv, vec2 p) {
  vec3 col = uHigh * 0.04 * (1.0 - abs(p.y));
  for (int i = 0; i < 6; i++) {
    float fi = float(i);
    float k = fi / 5.0;
    float band = k < 0.3 ? uEnergy.x : (k < 0.7 ? uEnergy.y : uEnergy.z);
    float amp = 0.05 + 0.05 * band + 0.04 * uBloom;
    float y = (k - 0.5) * 0.55 * (1.0 - 0.45 * uTension)
      + amp * sin(p.x * (2.2 + fi * 0.41) + uTime * (0.55 + 0.12 * fi) + fi * 1.7)
      + 0.05 * (noise(vec2(p.x * 1.3 + fi * 3.1, uTime * 0.15)) - 0.5);
    float d = abs(p.y - y);
    float w = 0.006 + 0.004 * band;
    vec3 tint = mix(uLow, uHigh, k);
    col += tint * (0.55 * exp(-d * d / (w * w)) + 0.1 * exp(-d * 30.0));
  }
  return col;
}`,

  // İki kollu sarmal gökada, eğik açıdan. Kollar ve toz birlikte döner; açılımda gökada büyür,
  // gerilimde çekirdeğe toplanır. Yıldızlar kollarda sıklaşır.
  galaxy: `
vec3 scene(vec2 uv, vec2 p) {
  vec2 q = rot(0.45) * p;
  q.y *= 2.1;
  q *= 0.7 / (1.0 + 0.2 * uBloom - 0.15 * uTension);
  float spin = uTime * 0.12;
  vec2 s = rot(spin) * q;
  float r = length(s);
  float a = atan(s.y, s.x);
  float arm = pow(max(0.5 + 0.5 * cos(2.0 * a - 5.0 * log(r + 0.02)), 0.0), 2.5);
  float dust = fbm(s * 5.0 + 3.0);
  float disc = exp(-r * 2.6);
  float body = disc * (0.25 + 0.75 * arm) * (0.5 + 0.5 * dust);
  vec3 tint = mix(uHigh, uLow, clamp(r * 1.6, 0.0, 1.0));
  vec3 col = tint * 0.8 * body;
  col += mix(uHigh, vec3(1.0), 0.6) * 0.6 * exp(-r * 12.0);
  vec2 g = s * 55.0;
  vec2 cell = floor(g);
  float h = hash12(cell);
  float d = length(fract(g) - (hash22(cell + 5.0) * 0.6 + 0.2));
  col += mix(uLow, vec3(1.0), 0.6) * step(1.0 - 0.12 * arm * disc * 3.0, h)
    * smoothstep(0.12, 0.0, d) * 0.5;
  col += vec3(0.75, 0.8, 1.0) * stars(p + 9.0, 80.0) * (1.0 - disc);
  return col;
}`,

  // Yağmurlu bir camın ardında bulanık şehir ışıkları (iki katman). Camda duran damlalar
  // ardındaki ışığı ters çevirir; ara sıra bir damla süzülür. Işıklar vuruşlarla değil, akış
  // saatiyle yavaşça kayar.
  rain: `
vec3 bokeh(vec2 p) {
  vec3 col = vec3(0.0);
  for (int layer = 0; layer < 2; layer++) {
    float scale = 4.0 + 3.0 * float(layer);
    vec2 g = p * scale + vec2(uTime * 0.05 * (1.0 + float(layer)), float(layer) * 7.0);
    vec2 cell = floor(g);
    for (int y = -1; y <= 1; y++) {
      for (int x = -1; x <= 1; x++) {
        vec2 c = cell + vec2(float(x), float(y));
        vec2 h = hash22(c + float(layer) * 13.0);
        if (h.y > 0.55) continue;
        float d = length(g - c - h);
        float radius = 0.28 + 0.2 * hash12(c + 3.0);
        float disc = smoothstep(radius, radius - 0.06, d);
        vec3 tint = mix(uLow, uHigh, hash12(c + 9.0));
        col += tint * disc * (0.16 + 0.2 * hash12(c + 21.0));
      }
    }
  }
  return col * smoothstep(0.6, -0.4, p.y);
}

vec3 scene(vec2 uv, vec2 p) {
  vec3 col = bokeh(p) + uHigh * 0.04;
  vec2 g = p * vec2(18.0, 12.0);
  vec2 cell = floor(g);
  vec2 h = hash22(cell + 41.0);
  float fall = fract(uTime * 0.04 * (0.5 + h.x) + h.y);
  vec2 at = vec2(h.x * 0.6 + 0.2, mix(0.85, 0.15, h.y > 0.85 ? fall : 0.5) + (h.y - 0.5) * 0.3);
  vec2 off = (fract(g) - at) * vec2(1.0, 1.5);
  float d = length(off);
  float drop = smoothstep(0.2, 0.17, d) * step(0.35, h.y);
  vec3 seen = bokeh(p - off * 0.12) * 1.3 + uHigh * 0.05;
  col = mix(col, seen, drop);
  col += vec3(0.9) * 0.25 * drop * smoothstep(0.08, 0.0, length(off - vec2(-0.06, 0.07)));
  col *= 1.0 - 0.35 * drop * smoothstep(0.12, 0.2, d);
  return col;
}`,
};

const MAIN = `
void main() {
  vec2 uv = gl_FragCoord.xy / uResolution;
  vec2 p = (gl_FragCoord.xy - 0.5 * uResolution) / uResolution.y;
  vec3 light = max(scene(uv, p), vec3(0.0));
  float gain = ${SHADER_LEVEL_FLOOR.toFixed(4)} + ${(1 - SHADER_LEVEL_FLOOR).toFixed(4)} * uLevel;
  vec3 col = uBack + light * gain;
  col += (hash12(gl_FragCoord.xy) - 0.5) / 255.0;
  outColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

/** Sahnenin tam parça gölgelendiricisi. */
export function fragmentSource(id: ShaderSceneId): string {
  return `${PRELUDE}\n${SCENES[id]}\n${MAIN}`;
}
