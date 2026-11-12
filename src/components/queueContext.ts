import { createContext } from "react";
import type { EnqueuePlace } from "../lib/queue";

/** Kütüphane panelinin şarkı satırlarına ve sayfalarına verdiği "sıraya ekle" işlemi. */
export interface QueueActions {
  /** Şarkıları çalma sırasına ekler ve kısa bir bildirim gösterir. */
  add: (paths: string[], place: EnqueuePlace) => void;
}

/** Panel işlemleri vermediyse (ör. tek başına çizilen liste) sıraya ekleme düğmeleri görünmez. */
export const QueueContext = createContext<QueueActions | null>(null);
