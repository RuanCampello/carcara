# Carcará

> From the Brazilian sertão, built to outlast any weather.

Carará is an open-source portfolio tracker for long-term, buy-and-hold investors.
It aims to bring toghter what is usually spread across several services (some paid): consolidated fixed income and equities, returns measured against benchmarks and a scoring method that sets a target weight for each asset and tells you what to buy with your next contribution.

## Running it

```sh
docker compose up -d
```

Then open <http://localhost:3000> and create your account. The first start downloads the prices since 1994, so the assets show up after a few minutes.

To let other people create accounts, to recover forgotten passwords by e-mail (through [Brevo](https://www.brevo.com)), or to sign in with GitHub or Google, set the variables listed in `compose.yml` in a `.env` file. The callback addresses are `PUBLIC_URL/api/oauth/github/callback` and `PUBLIC_URL/api/oauth/google/callback`.
