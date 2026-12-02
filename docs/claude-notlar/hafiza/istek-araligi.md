---
name: istek-araligi
description: "UYAP istekleri arası bekleme: 3–4 sn arası rastgele; 12 sn 'çok fazla' (kullanıcı kararı 29.11.2026)"
metadata:
  type: feedback
---

Kullanıcı (29.11.2026, kendi sözü): "12 saniye çok fazla ya. 3 saniye ile 4 saniye arası asimetrik beklemeler iyidir."

**Why:** 2.604 kalemlik sorgu işi, ağ hatasından sonra kendiliğinden 12 sn aralığa düşüp öyle kaldı (≈ 25 saat); ikinci
işte aralık 15 sn'ye çıktı ve iş 15 dakika hiç ilerlemedi. Kullanıcı ekranda hareket göremedi ("hiçbir hareket yok").

**How to apply:**
- İcra toplu işlerinde bekleme her istekte 3–4 sn arasında rastgeledir (`icra_guncelle::ISTEK_ARASI_SN` = 3,5 ortalama,
  `ISTEK_OYNAMA_SN` = 1; `evrak_toplu::Indirme::bekleme`). Tahminler ortalamayla hesaplanır; arayüz "3–4 sn" yazar.
- Ağ hatasında aralık en çok 7 sn'ye çıkar (`YAVAS_EN_COK_SN`) ve 20 hatasız istekten sonra kendiliğinden geri iner
  (`HIZLANMA_ESIGI`). Daha uzun sabit beklemeler önerme; UYAP'ı korumak için istek SAYISINI azalt ([[oncelik-sirasi]]).
- Uzun işte ilerleme görünür olmalı: kullanıcı hareketsiz ekranı "takıldı" sanıyor ([[tiklama-bekleme-sevmiyor]]).
