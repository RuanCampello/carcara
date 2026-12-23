/** reads a number typed the Brazilian way, such as "1.234,56", into "1234.56", or null if it is not one */
export function parseDecimal(text: string, decimals: number, limit: number) {
  const typed = text.trim();
  const grouped = typed.includes(",") || /^[1-9]\d{0,2}(\.\d{3})+$/.test(typed);
  const number = grouped ? typed.replaceAll(".", "").replace(",", ".") : typed;
  const fraction = decimals > 0 ? `(\\.\\d{1,${decimals}})?` : "";
  const valid = new RegExp(`^\\d+${fraction}$`).test(number) && Number(number) < limit;
  return valid ? number : null;
}
