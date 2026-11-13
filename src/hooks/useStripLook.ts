import { useCallback, useState } from "react";
import {
  loadDropEffect,
  loadStripStyle,
  saveStripLook,
  type DropEffect,
  type StripStyle,
} from "../lib/stripDraft";

export interface StripLookControls {
  style: StripStyle;
  drop: DropEffect;
  setStyle: (style: StripStyle) => void;
  setDrop: (drop: DropEffect) => void;
}

/** Şarkı haritası şeridinin görünümü ve drop efekti (Ayarlar); seçim hatırlanır. */
export function useStripLook(): StripLookControls {
  const [look, setLook] = useState(() => ({ style: loadStripStyle(), drop: loadDropEffect() }));
  const setStyle = useCallback((style: StripStyle) => {
    setLook((prev) => {
      saveStripLook(style, prev.drop);
      return { ...prev, style };
    });
  }, []);
  const setDrop = useCallback((drop: DropEffect) => {
    setLook((prev) => {
      saveStripLook(prev.style, drop);
      return { ...prev, drop };
    });
  }, []);
  return { ...look, setStyle, setDrop };
}
