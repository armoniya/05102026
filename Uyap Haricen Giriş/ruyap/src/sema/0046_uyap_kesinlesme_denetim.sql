-- Borçlu bazında UYAP kesinleşme denetimi (07.12.2026, kullanıcı: "Uyapta kesinleştirilmiş ise kesinleşmiştir").
-- UYAP'ın kesinleşen borçlu listesi (getTakibiKesinlesenBorcluListesi_brd) bazı kesinleşmiş borçluları göstermiyor
-- (örnek: 2018 tarihli dosyada UYAP penceresinden sorgu yapılabiliyor ama listede yok). Listede çıkmayan, programın
-- hesabıyla kesinleşmiş borçlu `dosya_icra_kesinlesme.ajx` ile tek tek sorulur (hak düşmez). Bu denetim "kesinleşmiş"
-- dediyse işaret konur: sonraki liste okumaları onu "kesinleşmedi"ye çevirmez. Sorgu UYAP'ta "kesinleşmemiş"
-- gerekçesiyle reddedilirse işaret kalkar.
ALTER TABLE dosya_taraf ADD COLUMN uyap_kesinlesme_denetim boolean NULL;
