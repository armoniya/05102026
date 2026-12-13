---
name: uyap-arayuz-bicim
description: "13.12.2026: UYAP'ın kendi öğelerini (menü, uyarı, yazı, düğme, simge; dosya penceresi hariç) bizim biçimimize çevirme planı; tüm temalarda"
metadata:
  type: project
---

Plan: `docs/claude-notlar/planlar/uyap-arayuz-bicim.md`. Kararlar: biçim tüm temalarda (UYAP / Koyu yalnız renk
paleti olarak kalır), UYAP simgeleri kendi simgelerimizle değişir, iş ayrı dalda, envanterde sayfa kopyaları depo
dışında tutulup iş bitince silinir.

**Why:** [[uyap-tasarimindan-kopus]] ilkesinin renkten sonraki adımı; kullanıcı UYAP'ın hiçbir tasarım öğesinin
kalmamasını istiyor.
**How to apply:** Yeni kurallar `bicim.css`'e, `.dosya-sorgula-popup` dışında; UYAP düğmesi gizlenmez / örtülmez.
DESIGN.md'deki "UYAP ve Koyu temalarında UYAP görünümü" istisnası artık yalnız renk için geçerli.
