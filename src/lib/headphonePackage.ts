// Kulaklık paketinin (AutoEq'in hazır profilleri) arayüz metinleri. Arama ve doğrulama çekirdekte
// (`src-tauri/src/headphone_package.rs`); burada yalnızca gösterilecek metin hazırlanır.
import type { HeadphonePackageInfo } from "./bindings/HeadphonePackageInfo";
import type { HeadphonePreset } from "./bindings/HeadphonePreset";

/** Sonucun kaynak etiketi: "oratory1990 / Harman kulak üstü 2018 · önerilen". */
export function presetSource(preset: HeadphonePreset): string {
  let label = preset.rig ? `${preset.source} (${preset.rig})` : preset.source;
  if (preset.target) label += ` / ${preset.target}`;
  if (preset.recommended) label += " · önerilen";
  return label;
}

/** Kurulumdan sonra gösterilen bilgi. */
export function installNotice(info: HeadphonePackageInfo): string {
  const count = info.profiles.toLocaleString("tr-TR");
  const skipped =
    info.skipped > 0
      ? ` (${info.skipped.toLocaleString("tr-TR")} profil okunamadığı için atlandı)`
      : "";
  return `Kulaklık paketi kuruldu: ${count} profil${skipped}.`;
}
