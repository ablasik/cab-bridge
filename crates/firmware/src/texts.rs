//! Texts of the settings page. The code uses the English one, a missing translation shows it.

use crate::config::Language;

struct Text {
    english: &'static str,
    polish: &'static str,
}

const fn text(english: &'static str, polish: &'static str) -> Text {
    Text { english, polish }
}

/// In the language of the desk.
pub fn translate(english: &str, language: Language) -> &str {
    let known = TEXTS.iter().find(|text| text.english == english);
    match language {
        Language::Polish => known.map_or(english, |text| text.polish),
        Language::English => english,
    }
}

/// Whether there is a translation.
pub fn is_known(english: &str) -> bool {
    TEXTS.iter().any(|text| text.english == english)
}

static TEXTS: &[Text] = &[
    text("Exactly at zero", "Dokładnie na zerze"),
    text("To zero", "Do zera"),
    text("counts", "imp."),
    text("toward braking", "w stronę hamowania"),
    text("toward drive", "w stronę jazdy"),
    text("Unknown calibration point", "Nieznany punkt kalibracji"),
    text(
        "Brightness and volume are 0 to 100",
        "Jasność i głośność mają zakres od 0 do 100",
    ),
    text(
        "Neutral is too close to an end stop.",
        "Położenie neutralne jest zbyt blisko ogranicznika.",
    ),
    text(
        "Store both end stops before neutral.",
        "Zapisz oba skrajne położenia przed ustawieniem zera.",
    ),
    text(
        "This lever does not use a manual neutral point.",
        "Ta dźwignia nie wymaga ręcznego ustawiania zera.",
    ),
    text("OFF", "OFF"),
    text("Maximum", "Maksimum"),
    text(
        "Store OFF at the low stop, then maximum at the opposite stop.",
        "Zapisz OFF przy dolnym ograniczniku, potem maksimum przy przeciwnym.",
    ),
    text("Automatic zero", "Zero wyliczone z krańców"),
    text("Stored neutral", "Zapisane zero"),
    text(
        "Store both hard stops. Neutral is calculated halfway between them. Each press saves immediately.",
        "Zapisz oba skrajne położenia przy oporze. Pulpit sam wyznaczy zero w połowie zakresu. Każdy punkt zapisuje się od razu.",
    ),
    text(
        "Store both ends first. Then store the actual neutral detent. Each press saves immediately.",
        "Zapisz oba końce zakresu, potem ustaw dźwignię w zatrzasku zera. Każdy punkt zapisuje się od razu.",
    ),
    text(
        "Check the sensor and store both hard stops again.",
        "Sprawdź czujnik i ponownie zapisz oba końce przy oporze.",
    ),
    text("Store point", "Zapisz punkt"),
    text("Saved", "Zapisano"),
    text("Add", "Dodaj"),
    text("App disconnected", "Aplikacja rozłączona"),
    text("App connected", "Aplikacja połączona"),
    text("Tests", "Testy"),
    text("Levers", "Dźwignie"),
    text("Buttons", "Przyciski"),
    text("Direct button panel", "Panel przycisków"),
    text("Modular desk", "Pulpit modułowy"),
    text("Module, type and response", "Moduł, typ i reakcja dźwigni"),
    text(
        "Clear all stored points for this lever?",
        "Usunąć wszystkie zapisane punkty tej dźwigni?",
    ),
    text(
        "Move to each stop in order. Each press saves a point immediately.",
        "Ustaw dźwignię kolejno na obu końcach zakresu. Punkty zapisują się od razu.",
    ),
    text(
        "Press a physical button to see its input number.",
        "Naciśnij przycisk na pulpicie, aby sprawdzić numer wejścia.",
    ),
    text(
        "These changes take effect after saving and restarting the desk.",
        "Zmiany zaczną działać po zapisaniu i ponownym uruchomieniu pulpitu.",
    ),
    text("Calibration", "Kalibracja"),
    text("Wiring", "Okablowanie"),
    text("Language", "Język"),
    text(
        "CabBridge sets the language of the screen while it is connected.",
        "Gdy CabBridge jest połączony, to on ustawia język ekranu.",
    ),
    text("Screen theme", "Motyw ekranu"),
    text("Dark", "Ciemny"),
    text("Light", "Jasny"),
    text("Screen brightness", "Jasność ekranu"),
    text("Button lamps", "Lampki przycisków"),
    text("Bright", "Jasne"),
    text("Dim", "Ciemne"),
    text("Network name", "Nazwa sieci"),
    text("Password", "Hasło"),
    text("Password of the desk", "Hasło pulpitu"),
    text("Name", "Nazwa"),
    text("password", "hasło"),
    text(
        "A browser on your Wi-Fi asks for both. CabBridge learns the password by itself when the DATA cable is plugged in once.",
        "Przeglądarka w Twojej sieci Wi-Fi zapyta o jedno i drugie. CabBridge pozna hasło sam, gdy raz podłączysz kabel DATA.",
    ),
    text(
        "Make a new password? Every computer that uses Wi-Fi then needs the DATA cable once more.",
        "Utworzyć nowe hasło? Każdy komputer, który używa Wi-Fi, trzeba będzie jeszcze raz podłączyć kablem DATA.",
    ),
    text("New password", "Nowe hasło"),
    text(
        "The name is cabbridge. The password is on the screen of the desk, on the page Status.",
        "Nazwa to cabbridge. Hasło jest na ekranie pulpitu, na stronie Stan.",
    ),
    text("firmware", "oprogramowanie"),
    text("Firmware update", "Aktualizacja oprogramowania"),
    text(
        "The Pico restarts as a USB drive. Copy the new file onto it: cabbridge-pico2w.uf2 for a Pico 2 W, cabbridge-pico2.uf2 for a Pico 2. This needs a USB cable to a computer. To cancel, unplug the desk. If the desk stays dead because copying broke off: unplug the charger, leave the cable to the computer in DATA, open the desk, hold BOOTSEL on the Pico while you plug the charger into POWER, and copy the file again.",
        "Pico uruchomi się jako dysk USB. Skopiuj na niego nowy plik: cabbridge-pico2w.uf2 dla Pico 2 W, cabbridge-pico2.uf2 dla Pico 2. Potrzebny jest kabel USB do komputera. Aby anulować, odłącz pulpit. Jeśli kopiowanie się przerwało i pulpit nie działa: odłącz ładowarkę, zostaw kabel do komputera w DATA, otwórz pulpit, przytrzymaj BOOTSEL na Pico, podłączając ładowarkę do POWER, i skopiuj plik jeszcze raz.",
    ),
    text("Save and restart", "Zapisz i uruchom ponownie"),
    text("Not used", "Nieużywane"),
    text("Potentiometer on GP26", "Potencjometr na GP26"),
    text("Potentiometer on GP27", "Potencjometr na GP27"),
    text("Potentiometer on GP28", "Potencjometr na GP28"),
    text("AS5600 on GP20 and GP21", "AS5600 na GP20 i GP21"),
    text("Left side, module", "Lewa strona, moduł"),
    text("Right side, module", "Prawa strona, moduł"),
    text("Direction buttons", "Przyciski kierunku"),
    text(
        "The button panel has three levers",
        "Panel przycisków ma trzy dźwignie",
    ),
    text(
        "The direction buttons need a lever module",
        "Przyciski kierunku wymagają modułu dźwigni",
    ),
    text(
        "Sensor not found, see Diagnosis",
        "Nie znaleziono czujnika, zobacz stronę Diagnostyka",
    ),
    text(
        "Magnet not found, see Diagnosis",
        "Nie znaleziono magnesu, zobacz stronę Diagnostyka",
    ),
    text("Needs calibration", "Wymaga kalibracji"),
    text("Neutral", "Neutralne"),
    text("Lever", "Dźwignia"),
    text("Drive", "Jazda"),
    text("Brake", "Hamulec"),
    text("Cruise", "Tempomat"),
    text(
        "The emergency brake zone is 0 to 25 %",
        "Strefa hamowania nagłego musi mieć od 0 do 25 %",
    ),
    text(
        "The neutral zone is 0 to 15 %",
        "Strefa neutralna musi mieć od 0 do 15 %",
    ),
    text("magnet gain", "wzmocnienie"),
    text("Button module found.", "Znaleziono moduł przycisków."),
    text(
        "No button module found.",
        "Nie znaleziono modułu przycisków.",
    ),
    text("One lamp", "Jedna lampka"),
    text("All lamps", "Wszystkie lampki"),
    text("End the test", "Zakończ test"),
    text("Controller does not answer", "Kontroler nie odpowiada"),
    text(
        "Save the change first, then calibrate the lever.",
        "Najpierw zapisz zmianę, potem skalibruj dźwignię.",
    ),
    text("Type", "Typ"),
    text(
        "Train brake or other, two ends",
        "Hamulec lub inna, dwa końce",
    ),
    text("Stored", "Zapamiętano"),
    text(
        "Restart as a USB drive? The controls stop until the new firmware is copied.",
        "Uruchomić jako dysk USB? Sterowanie nie będzie działać, dopóki nie skopiujesz nowego oprogramowania.",
    ),
    text("The Pico is now a USB drive", "Pico jest teraz dyskiem USB"),
    text(
        "This is the main board of the modular desk, its wiring cannot be changed",
        "To płyta główna pulpitu modułowego, jej okablowania nie można zmienić",
    ),
    text(
        "The main board of the modular desk does not answer",
        "Płyta główna pulpitu modułowego nie odpowiada",
    ),
    text(
        "Saved. The controller restarts.",
        "Zapisano. Kontroler uruchamia się ponownie.",
    ),
    text(
        "The lever sensor does not answer",
        "Czujnik dźwigni nie odpowiada",
    ),
    text(
        "That lever sensor's pins are taken in this layout",
        "Piny tego czujnika są zajęte w tym układzie",
    ),
    text(
        "Two levers use the same sensor",
        "Dwie dźwignie używają tego samego czujnika",
    ),
    text("not found", "nie znaleziono"),
    text(
        "The settings were changed on the screen or in CabBridge. Reload the page and try again.",
        "Ustawienia zmieniły się na ekranie albo w CabBridge. Odśwież stronę i spróbuj jeszcze raz.",
    ),
    text(
        "The settings of the desk have just changed. Try again.",
        "Ustawienia pulpitu właśnie się zmieniły. Spróbuj jeszcze raz.",
    ),
    text("Unknown lever", "Nieznana dźwignia"),
    text("No network found.", "Nie znaleziono żadnej sieci."),
    text(
        "Only 2.4 GHz networks are here, the Pico cannot use 5 GHz.",
        "Są tu tylko sieci 2,4 GHz, Pico nie obsługuje 5 GHz.",
    ),
    text("Other network", "Inna sieć"),
    text("Looking for networks", "Szukam sieci"),
    text("Search again", "Szukaj ponownie"),
    text("Connect", "Połącz"),
    text("This network has no password.", "Ta sieć nie ma hasła."),
    text("Show the password", "Pokaż hasło"),
    text("Connected", "Połączono"),
    text("no password", "bez hasła"),
    text("Connecting to", "Łączę z siecią"),
    text("Connected to", "Połączono z siecią"),
    text(
        "Done. Connect this phone to the same network and open http://cabbridge.local. The desk now ends its own network.",
        "Gotowe. Połącz telefon z tą samą siecią i otwórz http://cabbridge.local. Pulpit wyłącza teraz swoją sieć.",
    ),
    text(
        "This page is now also at http://cabbridge.local, and CabBridge can connect without a cable.",
        "Ta strona jest teraz też pod adresem http://cabbridge.local, a CabBridge połączy się bez kabla.",
    ),
    text("Change the network", "Zmień sieć"),
    text("Forget", "Zapomnij"),
    text(
        "Forget this network? CabBridge then needs the cable.",
        "Zapomnieć tę sieć? CabBridge będzie wtedy potrzebował kabla.",
    ),
    text("Wrong password for", "Złe hasło do sieci"),
    text("Not in range:", "Poza zasięgiem jest sieć"),
    text(
        "No answer, check the password of",
        "Brak odpowiedzi, sprawdź hasło do sieci",
    ),
    text(
        "Choose your network to use the desk without a cable to the computer.",
        "Wybierz swoją sieć, by używać pulpitu bez kabla do komputera.",
    ),
    text(
        "Not connected, the desk keeps trying.",
        "Brak połączenia, pulpit próbuje dalej.",
    ),
    text(
        "The network name has 1 to 32 characters",
        "Nazwa sieci ma od 1 do 32 znaków",
    ),
    text(
        "A Wi-Fi password has 8 to 63 characters",
        "Hasło Wi-Fi ma od 8 do 63 znaków",
    ),
    text("Lamp test", "Test lampek"),
    text(
        "Works without the game and ends by itself after two minutes. It needs the charger with 20 V.",
        "Działa bez gry i sam kończy się po dwóch minutach. Potrzebuje ładowarki z 20 V.",
    ),
    text("Settings", "Ustawienia"),
    text("USB gamepad", "Gamepad USB"),
    text(
        "For a game that CabBridge does not control. In the others leave it off, or the game gets every input twice.",
        "Dla gry, którą nie steruje CabBridge. W pozostałych zostaw wyłączony, bo gra dostałaby każdy ruch dwa razy.",
    ),
    text("Restart", "Uruchom ponownie"),
    text("Unsaved changes", "Niezapisane zmiany"),
    text("Undo", "Cofnij"),
    text("Braking", "Hamowanie"),
    text("Driving", "Jazda"),
    text("Brake released", "Hamulec luzuje"),
    text("Emergency brake", "Hamulec nagły"),
    text("Emergency braking", "Hamowanie nagłe"),
    text("Neutral zone", "Strefa neutralna"),
    text(
        "As wide as the notch, so that power starts at its edge.",
        "Tak szeroka jak zatrzask, by napęd zaczynał się na jego krawędzi.",
    ),
    text("Travel past full braking", "Ruch za pełnym hamowaniem"),
    text(
        "The emergency brake acts in the last 60 % of it. 0 is without an emergency brake.",
        "Hamulec nagły działa w ostatnich 60 % tego ruchu. 0 to brak hamulca nagłego.",
    ),
    text(
        "Changing it clears the stored range. A lever with neutral gives no power when its sensor fails, any other stays where it was.",
        "Zmiana kasuje zapamiętany zakres. Dźwignia z położeniem neutralnym nie daje napędu, gdy zawiedzie czujnik, inna zostaje tam, gdzie była.",
    ),
    text(
        "Driving, with a neutral position",
        "Jazda, z położeniem neutralnym",
    ),
    text("Sensor", "Czujnik"),
    text("Clear the range", "Wyczyść zakres"),
    text(
        "Choose a sensor to add this lever.",
        "Wybierz czujnik, by dodać tę dźwignię.",
    ),
    text("Diagnosis", "Diagnostyka"),
    text("Boards", "Płytki"),
    text("Power", "Zasilanie"),
    text("Buttons and lamps", "Przyciski i lampki"),
    text("Screen", "Ekran"),
    text("Controller", "Kontroler"),
    text("faults", "usterki"),
    text("warnings", "ostrzeżenia"),
    text("to try", "do sprawdzenia"),
    text("good", "w porządku"),
    text(
        "Repair the first fault, then look again: it can be the reason for the others. Unplug the desk before you touch a board.",
        "Usuń pierwszą usterkę i spójrz znowu: może być przyczyną pozostałych. Zanim dotkniesz płytki, odłącz pulpit.",
    ),
    text(
        "No fault found so far. Try what is still open: the desk notices it by itself.",
        "Na razie bez usterek. Sprawdź to, co zostało: pulpit sam to zauważy.",
    ),
    text(
        "Everything the desk can check is good.",
        "Wszystko, co pulpit może sprawdzić, jest w porządku.",
    ),
    text("Repair first", "Najpierw napraw"),
    text(
        "Press every button once. “Lamp” lights only the lamp of that button, for two minutes: the desk cannot see whether it is lit. If it stays dark, turn the button so that its + pin is at the printed +.",
        "Wciśnij raz każdy przycisk. „Lampka” zapala na dwie minuty tylko lampkę tego przycisku: pulpit nie widzi, czy ona świeci. Jeśli jest ciemna, obróć przycisk tak, by jego pin + był przy nadrukowanym +.",
    ),
    text("Lamp", "Lampka"),
    text("Test picture", "Obraz testowy"),
    text(
        "The desk shows the picture for a minute, or until you use a knob.",
        "Pulpit pokazuje obraz przez minutę albo do użycia gałki.",
    ),
    text("Looking for the boards.", "Szukam płytek."),
    text("SHP and CA", "Czuwak i SHP"),
    text("Horn 1", "Syrena 1"),
    text("Horn 2", "Syrena 2"),
    text("Sand", "Piasek"),
    text("Doors left", "Drzwi lewe"),
    text("Close doors", "Zamknij drzwi"),
    text("Doors right", "Drzwi prawe"),
    text("Spring brake", "Hamulec sprężynowy"),
    text("Release the brake", "Odblokowanie hamulca"),
    text("Cruise control", "Tempomat"),
    text("Shunting mode", "Tryb manewrowy"),
    text("Direction forward", "Kierunek przód"),
    text("Direction neutral", "Kierunek neutralny"),
    text("Direction reverse", "Kierunek tył"),
    text("Yellow knob, turn", "Żółta gałka, obrót"),
    text("Yellow knob, push", "Żółta gałka, wciśnięcie"),
    text("Blue knob, turn", "Niebieska gałka, obrót"),
    text("Blue knob, push", "Niebieska gałka, wciśnięcie"),
    text("Button", "Przycisk"),
    text("Press it.", "Wciśnij."),
    text("Turn it.", "Obróć."),
    text("Works.", "Działa."),
    text("Answers.", "Odpowiada."),
    text("Closed all the time.", "Cały czas zwarty."),
    text(
        "Look for a solder bridge at the part and at its plug, and for a wire to GND.",
        "Poszukaj mostka cyny przy tej części i przy jej wtyczce oraz przewodu zwartego z GND.",
    ),
    text(
        "Only one of its two contacts works.",
        "Działa tylko jeden z dwóch styków.",
    ),
    text("Display", "Wyświetlacz"),
    text(
        "The desk cannot see its own display. Show the test picture and compare.",
        "Pulpit nie widzi własnego wyświetlacza. Pokaż obraz testowy i porównaj.",
    ),
    text("Main board", "Płyta główna"),
    text(
        "The voltage is higher than 20 V.",
        "Napięcie jest wyższe niż 20 V.",
    ),
    text("It has no voltage.", "Nie ma napięcia."),
    text(
        "It has voltage, but its USB-C controller does not answer.",
        "Ma napięcie, ale jej kontroler USB-C nie odpowiada.",
    ),
    text(
        "The memory of its USB-C controller is not written, so it does not ask for 20 V.",
        "Pamięć jej kontrolera USB-C nie jest zapisana, więc nie zażąda on 20 V.",
    ),
    text(
        "Its USB-C controller works, but the voltage does not reach the Pico.",
        "Jej kontroler USB-C działa, ale pomiar napięcia nie dociera do Pico.",
    ),
    text(
        "This is neither 5 V nor 20 V.",
        "To nie jest ani 5 V, ani 20 V.",
    ),
    text(
        "Use a USB-C charger with 20 V and 1.5 A (30 W or more) and a cable with USB-C at both ends, in the socket POWER.",
        "Użyj ładowarki USB-C z 20 V i 1,5 A (30 W lub więcej) i kabla z USB-C na obu końcach, w gnieździe POWER.",
    ),
    text("12 V for the lamps", "12 V dla lampek"),
    text("5 V for the Pico", "5 V dla Pico"),
    text(
        "The converter for the 5 V does not hold its voltage. The Pico can stop at any moment.",
        "Przetwornica 5 V nie trzyma napięcia. Pico może w każdej chwili przestać działać.",
    ),
    text(
        "Do not drive with it. Unplug the ribbons and the button panel one after another. If it stays, check U2 on the main board.",
        "Nie prowadź z tą usterką. Odłączaj po kolei taśmy i panel przycisków. Jeśli nie zniknie, sprawdź U2 na płycie głównej.",
    ),
    text(
        "Shorted or overloaded: the switch U4 limits the current.",
        "Zwarcie albo przeciążenie: przełącznik U4 ogranicza prąd.",
    ),
    text(
        "The controller works as a button panel. That is wrong in a modular desk: its main board did not answer at the start.",
        "Kontroler działa jako panel przycisków. W pulpicie modułowym to błąd: płyta główna nie odpowiedziała przy starcie.",
    ),
    text("Button module", "Moduł przycisków"),
    text(
        "The angle sensor does not answer.",
        "Czujnik kąta nie odpowiada.",
    ),
    text(
        "Check the wires of the sensor: 3.3 V, GND, SDA on GP20, SCL on GP21.",
        "Sprawdź przewody czujnika: 3,3 V, GND, SDA na GP20, SCL na GP21.",
    ),
    text(
        "The sensor works, but it sees no magnet.",
        "Czujnik działa, ale nie widzi magnesu.",
    ),
    text(
        "Push the magnet cap onto the axle up to its stop and tighten its screw. Look whether the magnet is in it.",
        "Wsuń nasadkę magnesu na oś do oporu i dokręć jej wkręt. Sprawdź, czy magnes w niej jest.",
    ),
    text("noise", "szum"),
    text("travel", "ruch"),
    text(
        "The magnet is too strong or too close.",
        "Magnes jest za silny lub za blisko.",
    ),
    text(
        "The magnet is too weak or too far away.",
        "Magnes jest za słaby lub za daleko.",
    ),
    text(
        "Push the magnet cap onto the axle up to its stop and tighten its screw. The magnet has to be magnetised across its diameter.",
        "Wsuń nasadkę magnesu na oś do oporu i dokręć jej wkręt. Magnes musi być namagnesowany wzdłuż średnicy.",
    ),
    text("Some readings fail.", "Część odczytów się nie udaje."),
    text(
        "The reading is restless. Let the lever rest for some seconds.",
        "Odczyt jest niespokojny. Zostaw dźwignię na kilka sekund.",
    ),
    text(
        "If this stays, check the three wires of the potentiometer.",
        "Jeśli to nie minie, sprawdź trzy przewody potencjometru.",
    ),
    text(
        "The magnet gain is close to its limit.",
        "Wzmocnienie jest blisko granicy.",
    ),
    text(
        "Check the distance between the magnet and the sensor: the best gain is about 64.",
        "Sprawdź odstęp między magnesem a czujnikiem: najlepsze wzmocnienie to około 64.",
    ),
    text(
        "Move this lever from end to end.",
        "Przesuń tę dźwignię od końca do końca.",
    ),
    text(
        "If nothing changes, the magnet does not turn with the axle, or the wiper of the potentiometer is not connected.",
        "Jeśli nic się nie zmienia, magnes nie obraca się z osią albo suwak potencjometru nie jest podłączony.",
    ),
    text(
        "Works. Store its range on the page Levers.",
        "Działa. Zapamiętaj jej zakres na stronie Dźwignie.",
    ),
    text("Core of the controls", "Rdzeń sterowania"),
    text("Core of the screen and the network", "Rdzeń ekranu i sieci"),
    text(
        "The controls are read too slowly.",
        "Sterowanie jest odczytywane za wolno.",
    ),
    text(
        "Usually a chip does not answer in time. Repair the boards first.",
        "Zwykle któryś układ nie odpowiada na czas. Najpierw napraw płytki.",
    ),
    text("Fast enough.", "Wystarczająco szybki."),
    text(
        "It stops for more than a second.",
        "Zatrzymuje się na ponad sekundę.",
    ),
    text(
        "Close other browser windows with this page. If it stays, try without Wi-Fi.",
        "Zamknij inne okna przeglądarki z tą stroną. Jeśli to nie pomoże, spróbuj bez Wi-Fi.",
    ),
    text("Free memory", "Wolna pamięć"),
    text(
        "Little memory is left, the settings page may stay empty.",
        "Zostało mało pamięci, strona ustawień może się nie pokazać.",
    ),
    text(
        "Restart the desk and look at this number again. If it falls with time, that is a fault of the firmware.",
        "Uruchom pulpit ponownie i spójrz znowu na tę liczbę. Jeśli z czasem maleje, to błąd oprogramowania.",
    ),
    text("Enough.", "Wystarczy."),
    text("Last start", "Ostatni start"),
    text("The Pico does not know why.", "Pico nie zna przyczyny."),
    text("The power was switched on.", "Włączono zasilanie."),
    text(
        "The RUN pin was pulled low.",
        "Pin RUN został zwarty z GND.",
    ),
    text(
        "The settings or an update asked for it.",
        "Po zmianie ustawień lub aktualizacji.",
    ),
    text(
        "The firmware hung for 15 seconds.",
        "Oprogramowanie zawiesiło się na 15 sekund.",
    ),
    text(
        "Note what you did before it. If it comes back, unplug one board after another until it stays away.",
        "Zapisz, co było robione wcześniej. Jeśli to wróci, odłączaj płytki po kolei, aż przestanie.",
    ),
    text("A debugger asked for it.", "Uruchomił go debugger."),
    text("A spike on the 3.3 V supply.", "Skok napięcia na 3,3 V."),
    text(
        "Look for a loose plug and a short circuit on the 3.3 V wires.",
        "Poszukaj luźnej wtyczki i zwarcia na przewodach 3,3 V.",
    ),
    text(
        "The supply voltage broke down.",
        "Napięcie zasilania się załamało.",
    ),
    text(
        "Only for a modular desk: repair the line at 0 V first, then restart.",
        "Tylko dla pulpitu modułowego: najpierw napraw linię, która ma 0 V, potem uruchom ponownie.",
    ),
    text(
        "Close the game first: the desk restarts after saving, and its levers look for their zero.",
        "Najpierw zamknij grę: po zapisaniu pulpit uruchamia się ponownie, a dźwignie szukają zera.",
    ),
    text(
        "Open the desk by its own address",
        "Otwórz pulpit pod jego własnym adresem",
    ),
    text(
        "This feel belongs to the other type of lever",
        "Ta siła należy do innego rodzaju dźwigni",
    ),
    text(
        "The settings could not be stored. Try again.",
        "Nie udało się zapisać ustawień. Spróbuj ponownie.",
    ),
    text(
        "Close the game first: its lamps are in use.",
        "Najpierw zamknij grę: używa teraz lampek.",
    ),
    text(
        "Close the game first: this changes what the lever does.",
        "Najpierw zamknij grę: to zmienia działanie dźwigni.",
    ),
    text("Button panel", "Panel przycisków"),
    text("Lever module", "Moduł dźwigni"),
    text(
        "Lever modules are counted from the control module, as set on their switch MODULE NO.",
        "Moduły dźwigni liczy się od modułu sterującego, tak jak na ich przełączniku MODULE NO.",
    ),
    text("Lever modules", "Moduły dźwigni"),
    text("Night glow", "Nocna poświata"),
    text("Volume of the buzzer", "Głośność brzęczyka"),
    text(
        "It sounds with the lamps SHP and CA and at a new fault. 0 is silent.",
        "Odzywa się z lampkami SHP i CA oraz przy nowej usterce. 0 to cisza.",
    ),
    text(
        "Buttons whose lamp is off glow faintly, to find them in the dark.",
        "Przyciski ze zgaszoną lampką lekko się żarzą, by można je było znaleźć po ciemku.",
    ),
    text("Feel of the lever", "Opór dźwigni"),
    text(
        "Its motor imitates this lever. It needs the range between the two hard stops. Another feel also sets the travel past full braking.",
        "Silnik naśladuje tę dźwignię. Potrzebuje zakresu między dwoma twardymi oporami. Zmiana odczucia ustawia też ruch za pełnym hamowaniem.",
    ),
    text("No force", "Bez siły"),
    text("Looks for its zero, let go of it", "Szuka zera, puść ją"),
    text("No 20 V for its motor", "Brak 20 V dla jej silnika"),
    text("Motor", "Silnik"),
    text("The motor is off.", "Silnik jest wyłączony."),
    text(
        "The button panel does not answer, see Diagnosis.",
        "Panel przycisków nie odpowiada, zobacz stronę Diagnostyka.",
    ),
    text(
        "The power chip of the main board does not answer. Unplug the USB-C cable and plug it in again.",
        "Układ zasilania na płycie głównej nie odpowiada. Odłącz kabel USB-C i podłącz go znowu.",
    ),
    text("Supply", "Zasilanie z USB-C"),
    text(
        "The charger feeds lamps and motors.",
        "Ładowarka zasila lampki i silniki.",
    ),
    text(
        "Lamps, motors and the buttons of the lever modules need a USB-C charger with 20 V and 1.5 A (30 W or more).",
        "Lampki, silniki i przyciski modułów dźwigni potrzebują ładowarki USB-C z 20 V i 1,5 A (30 W lub więcej).",
    ),
    text("Invalid curve", "Nieprawidłowa charakterystyka"),
    text("Invalid haptics", "Nieprawidłowe ustawienia oporu"),
    text("Reload settings", "Odśwież ustawienia"),
    text("Wrong lever", "Niewłaściwa dźwignia"),
    text("Drive not ready", "Napęd nie jest gotowy"),
    text("Invalid test", "Nieprawidłowy test"),
    text("Lamp test unavailable", "Test lampek niedostępny"),
    text(
        "Good: a thin amber line along all four edges, then red, green, blue and white from the left, an even grey ramp, and no coloured dots in the fine patterns. Dark: contacts 1, 2 and 9 of the wide ribbon, or the display cable. Light without a picture: contacts 3 to 8.",
        "Dobrze: cienka bursztynowa linia przy wszystkich czterech krawędziach, od lewej czerwony, zielony, niebieski i biały, równe przejście szarości i żadnych kolorowych kropek w drobnych wzorach. Ciemno: styki 1, 2 i 9 szerokiej taśmy albo kabel wyświetlacza. Świeci bez obrazu: styki 3 do 8.",
    ),
    text(
        "This line does not leave 0 V, so no chip on it can answer.",
        "Ta linia stale ma 0 V, więc żaden układ na niej nie może odpowiedzieć.",
    ),
    text("Bus of the control module", "Magistrala modułu sterującego"),
    text(
        "Unplug the desk, take the cable BUTTON PANEL off the main board and start again. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.",
        "Odłącz pulpit, zdejmij kabel BUTTON PANEL z płyty głównej i uruchom znowu. Jeśli teraz działa, zwarcie jest w tym kablu lub na panelu, jeśli nie, na płycie głównej.",
    ),
    text(
        "The chip that reads the twelve buttons does not answer.",
        "Układ, który odczytuje dwanaście przycisków, nie odpowiada.",
    ),
    text(
        "The chip for the lamps of the left half does not answer.",
        "Układ lampek lewej połowy nie odpowiada.",
    ),
    text(
        "The chip for the lamps of the right half does not answer.",
        "Układ lampek prawej połowy nie odpowiada.",
    ),
    text(
        "None of its three chips answers.",
        "Żaden z jego trzech układów nie odpowiada.",
    ),
    text(
        "Check the cable between BUTTON PANEL of the main board and the panel. Its green lamp D11 shows whether it has 3.3 V.",
        "Sprawdź kabel między BUTTON PANEL na płycie głównej a panelem. Zielona lampka D11 na panelu pokazuje, czy ma on 3,3 V.",
    ),
    text(
        "Check the solder joints of this chip on the panel.",
        "Sprawdź luty tego układu na panelu.",
    ),
    text(
        "The chip that reports the state of the supply does not answer.",
        "Układ, który zgłasza stan zasilania, nie odpowiada.",
    ),
    text(
        "Check the solder joints of U8 on the main board.",
        "Sprawdź luty U8 na płycie głównej.",
    ),
    text(
        "No chip of the desk has this address.",
        "Żaden układ pulpitu nie ma tego adresu.",
    ),
    text(
        "Look for a solder bridge or a cold joint at the address pins of the chips on the button panel.",
        "Poszukaj mostka cyny lub zimnego lutu przy pinach adresu układów na panelu przycisków.",
    ),
    text("Looking for the lever modules.", "Szukam modułów dźwigni."),
    text(
        "No lever module answers.",
        "Żaden moduł dźwigni nie odpowiada.",
    ),
    text(
        "Some answers of this module are lost.",
        "Część odpowiedzi tego modułu ginie.",
    ),
    text(
        "Check the plugs of the ribbon: a contact is loose.",
        "Sprawdź wtyczki taśmy: któryś styk jest luźny.",
    ),
    text(
        "Answers, but no lever uses it. Choose it on the page Levers.",
        "Odpowiada, ale nie używa go żadna dźwignia. Wybierz go na stronie Dźwignie.",
    ),
    text("Its lever looks for its zero.", "Jego dźwignia szuka zera."),
    text(
        "Unplug the desk now and try another charger. If this stays, check R3 and R4 on the main board.",
        "Odłącz teraz pulpit i weź inną ładowarkę. Jeśli to nie pomoże, sprawdź R3 i R4 na płycie głównej.",
    ),
    text(
        "Plug the charger into the socket POWER, not into the Pico. Then check the fuse F1 on the main board.",
        "Podłącz ładowarkę do gniazda POWER, nie do Pico. Potem sprawdź bezpiecznik F1 na płycie głównej.",
    ),
    text(
        "Check the solder joints of U1 on the main board.",
        "Sprawdź luty U1 na płycie głównej.",
    ),
    text(
        "Unplug the USB-C cable and plug it in again. If this stays, check U1 on the main board.",
        "Odłącz kabel USB-C i podłącz go znowu. Jeśli to nie pomoże, sprawdź U1 na płycie głównej.",
    ),
    text(
        "Check R3 and R4 on the main board.",
        "Sprawdź R3 i R4 na płycie głównej.",
    ),
    text(
        "Measure the voltage at C15 of the main board. If it is right there, check R3 and R4. If not, try another charger.",
        "Zmierz napięcie na C15 płyty głównej. Jeśli tam jest dobre, sprawdź R3 i R4. Jeśli nie, weź inną ładowarkę.",
    ),
    text(
        "Lamps, motors and the buttons of the lever modules stay off with this charger.",
        "Z tą ładowarką lampki, silniki i przyciski modułów dźwigni nie działają.",
    ),
    text(
        "Enough for lamps and motors.",
        "Wystarczy na lampki i silniki.",
    ),
    text(
        "Unplug the ribbons and the button panel one after another. The last one has the short circuit. With none left check the main board.",
        "Odłączaj po kolei taśmy i panel przycisków. Zwarcie jest w tym, co odłączono ostatnio. Jeśli nic nie zostało, sprawdź płytę główną.",
    ),
    text(
        "The converter for the 12 V does not run.",
        "Przetwornica 12 V nie działa.",
    ),
    text(
        "Check U3 on the main board. Its green lamp 12V shows the same.",
        "Sprawdź U3 na płycie głównej. Zielona lampka 12V pokazuje to samo.",
    ),
    text(
        "Switched on. The desk cannot measure it behind the switch, so light a lamp below.",
        "Włączone. Pulpit nie może go zmierzyć za przełącznikiem, więc zapal lampkę poniżej.",
    ),
    text(
        "All dark: measure pin 3 of BUS LEFT on the main board. Without 12 V check U4 there.",
        "Wszystkie ciemne: zmierz pin 3 wtyczki BUS LEFT na płycie głównej. Gdy nie ma 12 V, sprawdź tam U4.",
    ),
    text(
        "Only for a modular desk: check the solder joints of U1, U8, R21 and R22 on the main board, then restart.",
        "Tylko dla pulpitu modułowego: sprawdź luty U1, U8, R21 i R22 na płycie głównej, potem uruchom ponownie.",
    ),
    text(
        "Button panel: check the wires of the sensor and of the button module. Modular desk: unplug it and take the cable BUTTON PANEL off the main board. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.",
        "Panel przycisków: sprawdź przewody czujnika i modułu przycisków. Pulpit modułowy: odłącz go i zdejmij kabel BUTTON PANEL z płyty głównej. Jeśli teraz działa, zwarcie jest w tym kablu lub na panelu, jeśli nie, na płycie głównej.",
    ),
    text(
        "Its module needs a charger with 20 V. Repair the supply first.",
        "Jej moduł potrzebuje ładowarki z 20 V. Najpierw napraw zasilanie.",
    ),
    text(
        "Its module does not give an angle. Repair that first.",
        "Jej moduł nie podaje kąta. Najpierw napraw moduł.",
    ),
    text(
        "It looks for its zero. Keep your hands off it for some seconds.",
        "Szuka zera. Nie dotykaj jej przez kilka sekund.",
    ),
    text(
        "Check the plugs of the sensor cable: a contact is loose.",
        "Sprawdź wtyczki kabla czujnika: któryś styk jest luźny.",
    ),
    text(
        "If this stays, tighten the screw of the magnet cap.",
        "Jeśli to nie minie, dokręć wkręt nasadki magnesu.",
    ),
    text(
        "If this stays, the motor swings: choose no force for this lever and look whether it ends.",
        "Jeśli to nie minie, silnik się buja: wybierz dla tej dźwigni „Bez siły” i zobacz, czy to ustanie.",
    ),
    text(
        "If nothing changes, the belt does not turn with the lever, or the plug ENCODER is loose.",
        "Jeśli nic się nie zmienia, pasek nie obraca się z dźwignią albo wtyczka ENCODER jest luźna.",
    ),
    text(
        "Check the solder joints of the knob and the wide ribbon between the main board and the knob board.",
        "Sprawdź luty gałki i szeroką taśmę między płytą główną a płytką gałek.",
    ),
    text(
        "Watch the green lamp 5V of the main board while the lamps are lit. Then try another cable and charger.",
        "Obserwuj zieloną lampkę 5V na płycie głównej przy zapalonych lampkach. Potem weź inny kabel i inną ładowarkę.",
    ),
    text("The motor works.", "Silnik działa."),
    text(
        "The lever board does not answer.",
        "Płytka dźwigni nie odpowiada.",
    ),
    text(
        "Unplug the desk. Check the ribbon, with its red wire on pin 1, and the switch MODULE NO of the lever board: first module 1 on and 2 off, second module 1 off and 2 on. Without the green lamps 20V and 3V3 on the board it has no supply.",
        "Odłącz pulpit. Sprawdź taśmę, z czerwonym przewodem na pinie 1, i przełącznik MODULE NO płytki dźwigni: pierwszy moduł 1 on i 2 off, drugi moduł 1 off i 2 on. Gdy na płytce nie świecą zielone lampki 20V i 3V3, nie ma ona zasilania.",
    ),
    text(
        "The answers of the lever board are damaged.",
        "Odpowiedzi płytki dźwigni są uszkodzone.",
    ),
    text(
        "Two lever boards on one side with the same number answer together: check the switch MODULE NO of both. With one board check the plugs of the ribbon.",
        "Dwie płytki dźwigni po jednej stronie z tym samym numerem odpowiadają naraz: sprawdź przełącznik MODULE NO obu. Przy jednej płytce sprawdź wtyczki taśmy.",
    ),
    text(
        "The motor chip does not take a setting.",
        "Układ silnika nie przyjmuje ustawienia.",
    ),
    text(
        "Restart the desk. If this stays, note the number behind it: it names the setting.",
        "Uruchom pulpit ponownie. Jeśli to nie pomoże, zapisz numer obok: wskazuje to ustawienie.",
    ),
    text(
        "The motor chip found a short circuit at the motor. The lever has no force until the desk starts again.",
        "Układ silnika wykrył zwarcie przy silniku. Dźwignia nie ma siły do ponownego uruchomienia pulpitu.",
    ),
    text(
        "Unplug the desk. Check the plug MOTOR and its four wires: about 2.3 ohms between red and black and between yellow and blue, nothing between the pairs.",
        "Odłącz pulpit. Sprawdź wtyczkę MOTOR i jej cztery przewody: około 2,3 oma między czerwonym a czarnym i między żółtym a niebieskim, brak przejścia między parami.",
    ),
    text(
        "The motor is too hot, so the lever has no force. The angle still counts.",
        "Silnik jest za gorący, więc dźwignia nie ma siły. Kąt nadal działa.",
    ),
    text(
        "Let it cool down. If this comes back, something rubs: move the lever with the desk unplugged.",
        "Niech ostygnie. Jeśli to wróci, coś ociera: porusz dźwignią przy odłączonym pulpicie.",
    ),
    text(
        "The motor chip is too hot, so the lever has no force.",
        "Układ silnika jest za gorący, więc dźwignia nie ma siły.",
    ),
    text(
        "Let the desk cool down, then start it again.",
        "Poczekaj, aż pulpit ostygnie, i uruchom go ponownie.",
    ),
    text(
        "The wire of the temperature sensor is broken, so the lever has no force. The angle still counts.",
        "Przewód czujnika temperatury jest przerwany, więc dźwignia nie ma siły. Kąt nadal działa.",
    ),
    text(
        "Unplug the desk. Check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires.",
        "Odłącz pulpit. Sprawdź wtyczkę MOTOR TEMP: od 8 do 15 kiloomów między jej dwoma przewodami.",
    ),
    text(
        "The temperature sensor is shorted, or the motor is far too hot. The lever has no force.",
        "Czujnik temperatury jest zwarty albo silnik jest o wiele za gorący. Dźwignia nie ma siły.",
    ),
    text(
        "Unplug the desk and let the motor cool down. Then check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires.",
        "Odłącz pulpit i poczekaj, aż silnik ostygnie. Potem sprawdź wtyczkę MOTOR TEMP: od 8 do 15 kiloomów między jej dwoma przewodami.",
    ),
    text(
        "The lever went from stop to stop without passing the zero mark of its encoder.",
        "Dźwignia przeszła od oporu do oporu i nie minęła znaku zera swojego enkodera.",
    ),
    text(
        "Unplug the desk. Move the belt by one tooth on the small pulley, either way: then the mark lies in the travel. Store the range of the lever again afterwards. If that does not help, check the plug ENCODER.",
        "Odłącz pulpit. Przełóż pasek o jeden ząb na małym kole, w dowolną stronę: znak znajdzie się wtedy w zakresie ruchu. Potem zapamiętaj zakres tej dźwigni jeszcze raz. Jeśli to nie pomoże, sprawdź wtyczkę ENCODER.",
    ),
    text(
        "Something held the lever while it looked for its zero.",
        "Coś trzymało dźwignię, gdy szukała zera.",
    ),
    text(
        "The lever moved against its motor.",
        "Dźwignia poruszyła się wbrew silnikowi.",
    ),
    text(
        "Let go of it: it tries again after ten seconds. If nobody touched it, unplug the desk and check the plugs MOTOR and ENCODER.",
        "Puść ją: spróbuje znowu po dziesięciu sekundach. Jeśli nikt jej nie dotykał, odłącz pulpit i sprawdź wtyczki MOTOR i ENCODER.",
    ),
    text(
        "The stored range is not the travel between the two hard stops, so the lever has no force.",
        "Zapamiętany zakres to nie cały ruch między twardymi oporami, więc dźwignia nie ma siły.",
    ),
    text(
        "Store both ends again, right at the stops.",
        "Zapamiętaj oba końce jeszcze raz, przy samych oporach.",
    ),
    text(
        "The motor chip lost the angle and starts again.",
        "Układ silnika zgubił kąt i zaczyna od nowa.",
    ),
    text(
        "If this comes back, check the plugs ENCODER and MOTOR and the ribbon.",
        "Jeśli to wróci, sprawdź wtyczki ENCODER i MOTOR oraz taśmę.",
    ),
    text(
        "The charger is too weak for one more motor.",
        "Ładowarka jest za słaba na jeszcze jeden silnik.",
    ),
    text(
        "Three motors need a USB-C charger with 20 V and 2.25 A (45 W), four need 3 A (60 W).",
        "Trzy silniki potrzebują ładowarki USB-C z 20 V i 2,25 A (45 W), cztery 3 A (60 W).",
    ),
];
