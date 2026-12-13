---
name: uyaptan-al-secimi
description: "Dosyayı UYAP'tan al" düğmeleri ve UYAP kartındaki "Büroda güncelle" aynı seçim kutusunu sorar; seçenekler en kapsamlı
metadata:
  type: project
---

13.12.2026 kullanıcı kararı: "Üç butonu da en kapsamlı halde ele al. Kullanıcı basınca sorsun hangilerini güncelleyelim diye."
Büro penceresindeki üç "Dosyayı UYAP'tan al" düğmesi (`icra.js` `dosyaAlSor`) ve UYAP kartındaki "Büroya ekle / Büroda
güncelle", `buroya_ekle.js` içindeki aynı seçim kutusunu (`__cuBuroyaEkle.sor`, `SECENEKLER`) kullanır. Seçenekler:
taraflar, tebligat + PTT, hesap/tahsilat, safahat, haciz durumu (+ banka cevapları), evrak listesi + belgeler,
kesinleşme. Varsayılan hepsi açık; seçim `cokluuyapBuroyaEkleSecim2` anahtarında hatırlanır.

**Why:** eski düğmeler farklı parçalar alıyordu; haciz durumu hiçbirinde yoktu.
**How to apply:** yeni bir parça eklenirse `SECENEKLER` ve `istekGovdesi`ne ekle; sunucu `icra_guncelle::dosya_istegi`.
Aynı gün: maaşta barkodsuz işveren cevabı artık tebligata bağlı sayılıyor (`icra_haciz_liste::ayrinti_coz`, `maas_haczi.rs`).
