//! What the framework itself says, as Apple translates it in iOS 27. An app's own
//! translations go first.

use crate::resource::{Piece, StringCatalog};

macro_rules! words {
    ([$($language:literal)*] $($key:literal: [$($text:tt)*])*) => {
        pub(crate) static BUILT_IN: StringCatalog = StringCatalog {
            languages: &[$($language),*],
            strings: &[$(($key, &[$(words!(@ $text)),*])),*],
        };
    };
    // Around a value.
    (@ ($before:literal, $after:literal)) => { &[Piece::Text($before), Piece::Argument(0), Piece::Text($after)] };
    (@ $text:literal) => { &[Piece::Text($text)] };
}

// Sorted by key.
#[rustfmt::skip]
words! {
    ["en" "ar" "ca" "cs" "da" "de" "el" "es" "fi" "fr" "he" "hi" "hr" "hu" "id" "it" "ja" "ko" "nb" "nl" "pl" "pt-BR" "ro" "ru" "sk" "sl" "sv" "th" "tr" "uk" "vi" "zh-Hans" "zh-Hant"]
    "Blue": [
        "Blue" "أزرق" "Blau" "Modrá" "Blå" "Blau" "Μπλε" "Azul" "Sininen" "Bleu" "כחול" "नीला" "Plava" "Kék" "Biru" "Blu" "ブルー" "파란색" "Blå" "Blauw" "Niebieski" "Azul" "Albastru" "Синий" "Modrá" "Modra" "Blått" "สีน้ำเงิน" "Mavi" "Синій" "Lam" "蓝色" "藍色"
    ]
    "Check the spelling or try a new search.": [
        "Check the spelling or try a new search." "يرجى التحقق من التهجئة والمحاولة مرة أخرى." "Revisa l’ortografia o fes una altra cerca." "Zkontrolujte zadaný text nebo zadejte jiný." "Kontroller stavningen, eller prøv med en ny søgning." "Überprüfe die Schreibweise oder starte eine neue Suche." "Ελέγξτε την ορθογραφία ή κάντε μια νέα αναζήτηση." "Comprueba la ortografía o prueba con una nueva búsqueda." "Tarkista oikeinkirjoitus tai kokeile uutta hakua." "Vérifiez l’orthographe ou lancez une nouvelle recherche." "יש לבדוק את האיות או לנסות חיפוש חדש." "वर्तनी जाँचें या नई खोज करें।" "Provjerite pravopis ili pokušajte s novom pretragom." "Ellenőrizze a helyesírást, vagy próbálkozzon új kereséssel." "Periksa ejaan atau coba pencarian baru." "Verifica che non ci siano errori di battitura o esegui una nuova ricerca." "スペルをチェックするか、新規検索をしてみてください。" "맞춤법을 확인하거나 새로운 검색을 시도하십시오." "Kontroller stavemåten, eller prøv et annet søk." "Controleer de spelling of probeer een nieuwe zoekopdracht." "Sprawdź pisownię frazy lub użyj innej." "Verifique a ortografia ou tente uma nova busca." "Verificați ortografia sau încercați altă căutare." "Проверьте написание или\u{a0}попробуйте изменить запрос." "Skontrolujte pravopis alebo skúste vyhľadať niečo iné." "Preverite črkovanje ali izvedite novo iskanje." "Kontrollera stavningen eller försök med en ny sökning." "ตรวจสอบการสะกดหรือลองค้นหาใหม่" "Yazım denetimi yapın veya yeni bir arama deneyin." "Перевірте правопис або спробуйте новий запит." "Kiểm tra chính tả hoặc thử một tìm kiếm mới." "检查拼写或尝试新搜索词。" "檢查拼字或嘗試新的搜尋項目。"
    ]
    "Colors": [
        "Colors" "الألوان" "Colors" "Barvy" "Farver" "Farben" "Χρώματα" "Colores" "Värit" "Couleurs" "צבעים" "रंग" "Boje" "Színek" "Warna" "Colori" "カラー" "색상" "Farger" "Kleuren" "Kolory" "Cores" "Culori" "Цвета" "Farby" "Barve" "Färger" "สี" "Renkler" "Кольори" "Màu" "颜色" "顏色"
    ]
    "Delete": [
        "Delete" "حذف" "Elimina" "Smazat" "Slet" "Löschen" "Διαγραφή" "Eliminar" "Poista" "Supprimer" "מחיקה" "डिलीट करें" "Obriši" "Törlés" "Hapus" "Elimina" "削除" "삭제" "Slett" "Verwijder" "Usuń" "Apagar" "Ștergeți" "Удалить" "Vymazať" "Izbriši" "Radera" "ลบ" "Sil" "Видалити" "Xóa" "删除" "刪除"
    ]
    "Done": [
        "Done" "تم" "Fet" "Hotovo" "OK" "Fertig" "Τέλος" "OK" "Valmis" "OK" "סיום" "पूर्ण" "OK" "Kész" "Selesai" "Fine" "完了" "완료" "Ferdig" "Gereed" "Gotowe" "OK" "OK" "Готово" "Hotovo" "Dokončano" "Klar" "เสร็จสิ้น" "Bitti" "Готово" "Xong" "完成" "完成"
    ]
    "Edit": [
        "Edit" "تعديل" "Edita" "Upravit" "Rediger" "Bearbeiten" "Αλλαγές" "Editar" "Muokkaa" "Modifier" "עריכה" "संपादित करें" "Uredi" "Szerkesztés" "Edit" "Modifica" "編集" "편집" "Rediger" "Wijzig" "Edytuj" "Editar" "Editați" "Изменить" "Upraviť" "Uredi" "Ändra" "แก้ไข" "Düzenle" "Змінити" "Sửa" "编辑" "編輯"
    ]
    "Green": [
        "Green" "أخضر" "Verd" "Zelená" "Grøn" "Grün" "Πράσινο" "Verde" "Vihreä" "Vert" "ירוק" "हरा" "Zelena" "Zöld" "Hijau" "Verde" "グリーン" "초록색" "Grønn" "Groen" "Zielony" "Verde" "Verde" "Зеленый" "Zelená" "Zelena" "Grönt" "สีเขียว" "Yeşil" "Зелений" "Lục" "绿色" "綠色"
    ]
    "Grid": [
        "Grid" "شبكة" "Retícula" "Mřížka" "Net" "Gitter" "Πλέγμα" "Cuadrícula" "Ruudukko" "Grille" "רשת" "ग्रिड" "Rešetka" "Rács" "Grid" "Griglia" "グリッド" "격자" "Rutenett" "Raster" "Siatka" "Grade" "Grilă" "Сетка" "Mriežka" "Mreža" "Rutnät" "ตาราง" "Izgara" "Сітка" "Lưới" "网格" "格線"
    ]
    "No Results": [
        "No Results" "لا توجد نتائج" "Cap resultat" "Žádné výsledky" "Ingen resultater" "Keine Treffer" "Κανένα αποτέλεσμα" "Ningún resultado" "Ei tuloksia" "Aucun résultat" "אין תוצאות" "कोई परिणाम नहीं" "Bez rezultata" "Nincs találat" "Tidak Ada Hasil" "Nessun risultato" "結果なし" "결과 없음" "Ingen treff" "Niets gevonden" "Brak wyników" "Nenhum Resultado" "Niciun rezultat" "Не найдено" "Žiadne výsledky" "Ni rezultatov" "Inga träffar" "ไม่มีผลการค้นหา" "Hiç Sonuç Yok" "Немає результатів" "Không có kết quả" "无结果" "沒有結果"
    ]
    "No Results for “{}”": [
        ("No Results for “", "”") ("لا توجد نتائج للبحث \"", "\"") ("Cap resultat per a “", "”") ("Pro „", "“ nebyly nalezeny žádné výsledky") ("Ingen resultater for “", "”") ("Keine Ergebnisse für „", "“") ("Κανένα αποτέλεσμα για «", "»") ("No hay resultados para “", "”") ("Ei tuloksia haulle ”", "”") ("Aucun résultat pour «\u{a0}", "\u{a0}»") ("לא נמצאו תוצאות עם ״\u{2068}", "\u{2069}״.") ("“", "” के लिए कोई परिणाम नहीं") ("Nema rezultata za ”", "”") ("Nincs találat a következőre: „", "”") ("Tidak Ada Hasil untuk “", "”") ("Nessun risultato per “", "”") ("“", "”の検索結果なし") ("‘", "’에 대한 결과 없음") ("Ingen treff på «", "»") ("Geen resultaten voor '", "'") ("Brak wyników dla „", "”") ("Nenhum Resultado para “", "”") ("Niciun rezultat pentru „", "”") ("Нет результатов по\u{a0}запросу «", "»") ("Žiadne výsledky pre „", "“") ("Ni rezultatov za poizvedbo »", "«") ("Inga träffar för ”", "”") ("ไม่มีผลการค้นหาสำหรับ “", "”") ("“", "” için sonuç yok") ("Немає збігів для «", "»") ("Không có kết quả nào cho “", "”") ("未找到“", "”的相关结果") ("沒有「", "」的結果")
    ]
    "OK": [
        "OK" "موافق" "OK" "OK" "OK" "OK" "ΟΚ" "OK" "OK" "OK" "אישור" "ठीक" "OK" "OK" "OKE" "OK" "OK" "확인" "OK" "OK" "OK" "OK" "OK" "ОК" "OK" "V redu" "OK" "ตกลง" "Tamam" "OK" "OK" "好" "好"
    ]
    "Opacity": [
        "Opacity" "معدل التعتيم" "Opacitat" "Neprůhlednost" "Opacitet" "Deckkraft" "Αδιαφάνεια" "Opacidad" "Peittävyys" "Opacité" "אטימות" "अपारदर्शिता" "Neprozirnost" "Átlátszatlanság" "Opasitas" "Opacità" "不透明度" "불투명도" "Opasitet" "Ondoorzichtigheid" "Krycie" "Opacidade" "Opacitate" "Непрозрачность" "Nepriehľadnosť" "Neprosojnost" "Opacitet" "ความทึบ" "Opaklık" "Непрозорість" "Độ mờ" "不透明度" "不透明度"
    ]
    "Red": [
        "Red" "أحمر" "Vermell" "Červená" "Rød" "Rot" "Κόκκινο" "Rojo" "Punainen" "Rouge" "אדום" "लाल" "Crvena" "Vörös" "Merah" "Rosso" "レッド" "빨간색" "Rød" "Rood" "Czerwony" "Vermelho" "Roșu" "Красный" "Červená" "Rdeča" "Rött" "สีแดง" "Kırmızı" "Червоний" "Đỏ" "红色" "紅色"
    ]
    "Search": [
        "Search" "بحث" "Cerca" "Hledat" "Søg" "Suchen" "Αναζήτηση" "Buscar" "Haku" "Recherche" "חיפוש" "खोजें" "Pretraga" "Keresés" "Cari" "Cerca" "検索" "검색" "Søk" "Zoek" "Szukaj" "Buscar" "Căutare" "Поиск" "Vyhľadať" "Iskanje" "Sök" "ค้นหา" "Arayın" "Пошук" "Tìm kiếm" "搜索" "搜尋"
    ]
    "Share…": [
        "Share…" "مشاركة…" "Comparteix…" "Sdílet…" "Del…" "Teilen\u{a0}…" "Κοινή χρήση…" "Compartir…" "Jaa…" "Partager…" "שיתוף…" "शेयर करें…" "Dijeli…" "Megosztás…" "Bagikan…" "Condividi…" "共有…" "공유…" "Del…" "Deel…" "Udostępnij…" "Compartilhar…" "Partajați…" "Поделиться…" "Zdieľať…" "Deli\u{a0}…" "Dela…" "แชร์…" "Paylaş…" "Поширити…" "Chia sẻ…" "共享…" "分享⋯"
    ]
    "Sliders": [
        "Sliders" "أشرطة تمرير" "Reguladors" "Jezdce" "Mærker" "Regler" "Ρυθμιστικά" "Reguladores" "Liukusäätimet" "Curseurs" "מחוונים" "स्लाइडर्स" "Kliznici" "Csúszkák" "Penggeser" "Cursori" "スライダ" "슬라이더" "Skyveknapper" "Schuifbalken" "Suwaki" "Controles" "Glisoare" "Слайдеры" "Posuvníky" "Drsniki" "Reglage" "แถบเลื่อน" "Sürgüler" "Бігунці" "Thanh trượt" "滑块" "滑桿"
    ]
    "Time": [
        "Time" "الوقت" "Hora" "Čas" "Klokkeslæt" "Zeit" "Ώρα" "Hora" "Aika" "Heure" "שעה" "समय" "Vrijeme" "Idő" "Waktu" "Ora" "時刻" "시간" "Klokkeslett" "Tijd" "Czas" "Horário" "Ora" "Время" "Čas" "Čas" "Tid" "เวลา" "Saat" "Час" "Thời gian" "时间" "時間"
    ]
    "Today": [
        "Today" "اليوم" "Avui" "Dnes" "I dag" "Heute" "Σήμερα" "Hoy" "Tänään" "Aujourd’hui" "היום" "आज" "Danas" "Ma" "Hari ini" "Oggi" "今日" "오늘" "I dag" "Vandaag" "Dziś" "Hoje" "Astăzi" "Сегодня" "Dnes" "Danes" "Idag" "วันนี้" "Bugün" "Сьогодні" "Hôm nay" "今天" "今天"
    ]
}
