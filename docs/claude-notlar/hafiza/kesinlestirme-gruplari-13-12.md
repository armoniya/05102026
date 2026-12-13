---
name: kesinlestirme-gruplari-13-12
description: Kesinleştirme sekmesi 13.12.2026 kuralları — fiilen kesinleşmiş grubu, "Kesinleşmiş say" düğmesi, yeni takip kesinleşme bekleniyor'da
metadata:
  type: project
---

13.12.2026 kullanıcı: "uyapta kesinleşmiş veya mazbata bağladığım elle kesinleştirdiğim halde hala orada … bekleyen
dosyaları görmekten bıktım" ve "kesinleşme süresi bekleyenler oluyordu eskiden … dün 15 takip açtım".
`icra_kesinlestirme::grup_bul`:
- `fiilen_kesinlesti`: borçluya kesinleşme isteyen UYAP sorgusu (var/yok, mernis hariç) ya da tek borçlulu dosyada haciz
  kabul / gerçek yazı / cevap (`haciz_zincir`). Talep ve "durumu UYAP'tan al" işleri bunlara istek atmaz.
- "Kesinleşmiş say" (`POST kesinlesti_isaretle`, `elle_kesinlesti`): uyap_kesinlesti + uyap_kesinlesme_denetim = true.
- Yeni takip (açılış ≤ `YENI_TAKIP_GUN`=120 gün, iade değil, günü bilinmiyor) → `sure_isliyor` + "Tebliğ bekleniyor".

**Why:** UYAP okuması günlerce eski kalıyordu; 12.12'deki "günü bilinmeyen kesinleştirilebilir sayılmaz" düzeltmesi yeni
takipleri "tebliğ / mazbata bekleniyor"a itmişti.
**How to apply:** kural değişirse `grup_onceligi` testi ve uctan_uca senaryosu (açılış 2020'ye sabitlendi) birlikte.
İlgili: [[kesinlestirme-gruplari]].
