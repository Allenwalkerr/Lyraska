import { AURORA_MAX_LUMINANCE, auroraLuminance, type SkyState } from "./sky";

/**
 * Gölgelendirici sahneleri (galeri): her biri tek bir tam ekran parça gölgelendiricisinde çizilen
 * özgün sahneler. Hepsi gece göğünün saf hesabını (`stepSky`) paylaşır: parlaklığı değiştiren her
 * değer orada yumuşatılır, müziğin vuruşları
 * parlaklıktan çok akış hızına yansır. Sahnenin kendi kodu yalnızca görüntünün biçimini çizer;
 * parlaklığı tek bir çarpandan ([`sceneLevel`]) alır; çarpanın dar bandı tasarımdır.
 */

export type ShaderSceneId = "nebula" | "tunnel" | "kaleido" | "ribbons" | "galaxy" | "rain";

export interface ShaderSceneInfo {
  id: ShaderSceneId;
  name: string;
  /** Galeride adın altında görünen tek satır. */
  hint: string;
  /** Ekran okuyucunun okuduğu açıklama. */
  label: string;
}

/** Galerideki sırayla. */
export const SHADER_SCENES: ShaderSceneInfo[] = [
  {
    id: "nebula",
    name: "Bulutsu",
    hint: "Yıldızların önünde akan renkli toz; drop'ta açılır.",
    label: "Bulutsu: yıldızların önünde müziğe göre akan renkli gaz bulutları",
  },
  {
    id: "tunnel",
    name: "Işık tüneli",
    hint: "Işık çizgilerinden bir tünelde süzülme.",
    label: "Işık tüneli: vuruşlarla hızlanan, ışık çizgilerinden bir tünel",
  },
  {
    id: "kaleido",
    name: "Kaleydoskop",
    hint: "Altı aynalı, yavaşça dönen renk deseni.",
    label: "Kaleydoskop: altı aynada yansıyan, müziğe göre akan renk deseni",
  },
  {
    id: "ribbons",
    name: "İpek şeritler",
    hint: "Bas, orta ve tizin ayrı ayrı dalgalandırdığı ışık şeritleri.",
    label: "İpek şeritler: bas, orta ve tize göre dalgalanan ışık şeritleri",
  },
  {
    id: "galaxy",
    name: "Sarmal gökada",
    hint: "Yavaşça dönen kollar; drop'ta gökada açılır.",
    label: "Sarmal gökada: müziğe göre dönen yıldız kolları",
  },
  {
    id: "rain",
    name: "Yağmurlu cam",
    hint: "Camdaki damlaların ardında bulanık şehir ışıkları.",
    label: "Yağmurlu cam: damlaların ardında müziğe göre süzülen şehir ışıkları",
  },
];

export function isShaderScene(id: string): id is ShaderSceneId {
  return SHADER_SCENES.some((s) => s.id === id);
}

/**
 * Sahnenin en sönük hâlindeki parlaklık çarpanı (müzik yokken). Müzik sahnenin ışığını yalnızca
 * `1 − SHADER_LEVEL_FLOOR` kadar güçlendirir; gerisi biçime ve akışa yansır.
 */
export const SHADER_LEVEL_FLOOR = 0.72;

const CALM_LUMINANCE = auroraLuminance([0, 0, 0], 0);

/**
 * Sahnenin parlaklık çarpanının müzikle değişen kısmı (0..1): gece göğündeki perde parlaklığının
 * ([`auroraLuminance`]) kendi aralığına oranı (tekdüze artan bir dönüşüm).
 */
export function sceneLevel(state: Pick<SkyState, "energies" | "bloom">): number {
  const lum = auroraLuminance(state.energies, state.bloom);
  const level = (lum - CALM_LUMINANCE) / (AURORA_MAX_LUMINANCE - CALM_LUMINANCE);
  return Number.isFinite(level) ? Math.max(0, Math.min(1, level)) : 0;
}

/** Gölgelendiricinin uyguladığı parlaklık çarpanı (`SHADER_LEVEL_FLOOR` … 1). */
export function sceneGain(level: number): number {
  return SHADER_LEVEL_FLOOR + (1 - SHADER_LEVEL_FLOOR) * level;
}
