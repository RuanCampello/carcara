import type { AssetClass } from "@/features/positions/api";

/** a first set of criteria for whoever has none, to be changed at will */
export const suggestions: Partial<Record<AssetClass, string[]>> = {
  stock: [
    "Setor perene",
    "Lucro em 5 anos seguidos",
    "ROE acima de 10%",
    "Dívida menor que 3x EBITDA",
    "Margem estável",
    "Receita crescendo",
    "Paga proventos há 5 anos",
    "Payout sustentável",
    "Boa governança",
    "Mais de 30 anos de história",
    "Vantagem competitiva",
    "P/L razoável",
    "Pouca exposição ao dólar",
    "Liquidez alta",
  ],
  fii: [
    "Mais de 10 imóveis",
    "Vacância abaixo de 10%",
    "Boa localização",
    "Inquilinos diversificados",
    "Gestão com histórico",
    "P/VP abaixo de 1,1",
    "Rendimento estável há 3 anos",
    "Liquidez alta",
  ],
};
