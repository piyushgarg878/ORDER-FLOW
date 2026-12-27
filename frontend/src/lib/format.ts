// Money and quantity display. The backend stores paise and thousandths (ADR 061).

export function money(minor: number, currency = "INR"): string {
  const sym = currency === "INR" ? "₹" : `${currency} `;
  const v = minor / 100;
  return sym + (minor % 100 === 0 ? v.toLocaleString("en-IN") : v.toLocaleString("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
}

export function qty(milli: number): string {
  return String(Math.round(milli) / 1000);
}

/** Parse a price typed in rupees ("45", "45.5") into paise, or null if it is not a valid price. */
export function parsePriceToMinor(input: string): number | null {
  const t = input.trim().replace(/^₹\s*/, "");
  if (!/^\d{1,7}(\.\d{1,2})?$/.test(t)) return null;
  return Math.round(parseFloat(t) * 100);
}

export function minorToInput(minor: number): string {
  return minor % 100 === 0 ? String(minor / 100) : (minor / 100).toFixed(2);
}
