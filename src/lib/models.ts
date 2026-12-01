export function formatPrice(perToken: string): string {
  const value = Number(perToken) * 1_000_000;
  if (!Number.isFinite(value)) return "$0.00 / 1M";

  let text: string;
  if (value === 0) {
    text = "0.00";
  } else if (value >= 0.01) {
    text = value.toFixed(2);
  } else {
    text = value.toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
  }
  return `$${text} / 1M`;
}
