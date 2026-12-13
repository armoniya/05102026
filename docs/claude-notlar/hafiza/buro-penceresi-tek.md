---
name: buro-penceresi-tek
description: İcra Takip'te sağdaki ara panel kaldırıldı; satıra tıklayınca doğrudan dosya penceresi (Nedir/Ne oldu/Ne yapılacak) açılır
metadata:
  type: project
---

13.12.2026 kullanıcı kararı: "3 farklı büro penceresi var. Buna gerek yok. Nedir ne oldu ne yapılacak kısmı olan büro
penceresi ve uyap penceresi yeterli." `icra.js` `dosyaAc` artık `dpAc` çağırır; `panelCiz` yalnız `dpCiz` çizer (eski
panel kodu erişilmez kaldı, silinmedi). `dpKapat` `d.secili`yi de temizler (yenileme pencereyi yeniden açmasın).
Panelde kalan tek borçlu sağ tık menüsü (Mernis / yeniden tebliğ) artık yok; Kesinleştirme sekmesinin toplu işleri var.

**Why:** ara panel gereksiz bir adımdı.
**How to apply:** yeni dosya eylemi dosya penceresine konur, panele değil. Eski panel kodunu silmek ayrı bir temizlik işi.

Aynı gün toplu sorguda SGK alt sorguları seçilebilir oldu: seçim `buro_ayar` `toplu_sorgu_sgk_alt` anahtarında
(`icra_sorgu_sira::toplu_sgk_alt`); sıra kalemi alt sorgu tutmaz, son seçim bütün bekleyen SGK kalemlerine uygulanır.
