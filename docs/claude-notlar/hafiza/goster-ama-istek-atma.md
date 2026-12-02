---
name: goster-ama-istek-atma
description: "Bir kayda UYAP işlemi yapılamıyorsa onu listeden çıkarma: göster, nedenini yaz, yalnız UYAP isteği atma; ön denetimi ayrı adım yapma, iş kendisi yapsın"
metadata:
  type: feedback
---

Kullanıcı (29.11.2026, Sorgu / Haciz ekranları), sırasıyla:
- "Kesinleştirme olmayan dosyalar da görünsün ki kullanıcı kesinleştirmeyi kontrol etsin. Sadece istek atılmasın."
- "Pasife alınmış, elle değer girilmiş (konkordato, iflas gibi) borçluları da sorgulamasın ama listede göstersin. Burada
  amacımız veriyi toplu bir şekilde gösterip toplu olarak iş yönetmek ve en az tıkla, en az uyap işlemiyle yapmak unutma."
- "İş dosyayı uyaptan alırken kesinleşmeyi uyapta denetlesin, kesinleşme varsa kesinleşme sekmesindeki değeri güncellesin
  ve sorgu yapsın. Mümkün olan az uyap sorgusu ve tık ile işleri yürütmeyi mümkün kılan bir program istiyorum."

İki kez yanlış yazdım: önce "İtiraz, durdurma ve kesinleşmemiş dosyaları eklemeyelim" sözünü "listeden çıkar" diye
anladım (kastı: isteğe eklemeyelim); sonra kesinleşme denetimini kapalı bir seçenek yaptım (kastı: iş kendisi yapsın).
İki tur (≈ 2,5 saat) boşa gitti.

**Why:** birinci öncelik UYAP'ı yormamak, ikincisi en az tık ([[oncelik-sirasi]]); veriyi gizlemek ya da kullanıcıya ek
adım / ek işaret kutusu vermek değil. Görünmeyen kayıtta kullanıcı neyin eksik olduğunu fark edemez; ayrı ön adım da
"toplu iş yönetme"yi bozar.

**How to apply:** (benim genellemem) bir kayıt bir UYAP işi için uygun değilse üç şeyi ayır:
1. **Görünürlük:** listede kalsın, kendi durum grubunda görünsün, neden işlem yapılmadığı yazsın.
2. **İstek:** uygun olmadığı KESİN bilinen kayda istek atma; plan kutusu "N kayda istek atılmayacak (nedenleriyle)" desin.
3. **Belirsizlik:** uygun olup olmadığı bilinmiyorsa kullanıcıyı başka sekmeye / ayrı düğmeye yollama; iş, zaten attığı
   isteklerin yanında en ucuz denetimi kendisi yapsın, sonucu kaydetsin (bir daha sorulmasın) ve ilgili öteki ekranı da
   güncellesin. Varsayılan AÇIK olsun; kapatma seçeneği kalabilir.
Kullanıcı "eklemeyelim / almayalım" dediğinde görünürlüğü mü isteği mi kastettiği belirsizse kodu yazmadan önce tek
cümleyle sor. İlgili: [[secime-islem]], [[haciz-talebi-takibi]].
