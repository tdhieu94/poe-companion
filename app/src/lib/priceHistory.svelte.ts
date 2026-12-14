import { listen } from "@tauri-apps/api/event";
import type { PriceResult } from "./api";

/** Items priced this session, newest first; kept while switching pages. */
export const prices = $state({ history: [] as PriceResult[], pending: false, error: "" });

export function addPrice(r: PriceResult) {
  // A rare comes twice: first quick, then again (same id) with trade listings.
  const rest = prices.history.filter((h) => h.id !== r.id);
  prices.history = [r, ...rest].slice(0, 12);
  prices.error = "";
  prices.pending = false;
}

let started = false;
export function watchPrices() {
  if (started) return;
  started = true;
  listen<PriceResult>("price-check", (e) => addPrice(e.payload));
  listen("price-pending", () => (prices.pending = true));
  listen<string>("price-error", (e) => {
    prices.error = e.payload;
    prices.pending = false;
  });
}
