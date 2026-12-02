---
name: sutun-basligi-suzgeci
description: Her liste arayüzünde sütun başlığında süzgeç ve sıralama olmalı; taslakta bile unutma (kullanıcı uyarısı 28.11.2026)
metadata:
  node_type: memory
  type: feedback
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-28T17:48:27.928Z
---

Kullanıcı 28.11.2026'da Sorgu / Haciz / Satış taslağını beğendi ama uyardı: "listelerde sütun başlarına filtreleme eklemeyi unutmuşsun. Bizim her arayüzümüzde bu filtreleme oluyor. Dikkat edersen sevinirim."

**Why:** Sütun başlığı süzgeci (başlığa basınca açılan kutu: içinde ara, A→Z / Z→A, onay kutulu değer listesi, "Tümünü seç") bu programın bütün listelerinin ortak davranışı. Planda "aynı altyapı kullanılır" diye yazmıştım ama taslakta göstermedim; kullanıcı eksik sandı.

**How to apply:**
- Yeni bir liste ekranı tasarlarken ya da taslağını yaparken sütun başlığı süzgecini ilk sürümden koy; "sonra eklenir" deme.
- Konan süzgeçler tablonun üstünde etiket olarak görünsün (✕ ile kaldırılır), "Tümünü temizle" olsun; durum kartları aynı süzgeci kullansın.
- Gerçek kodda Dosya Listesi'nin altyapısını kullan (`icra.js` D(), dlAc, SUZGEC; sunucuda Filtre.sutun ve sıra kuralı).
- İlgili: [[oncelik-sirasi]], [[secime-islem]].
