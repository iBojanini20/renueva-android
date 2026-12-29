//! Traduce al español las instrucciones de botones que la wiki de LineageOS trae en inglés
//! (campos `download_boot` y `recovery_boot`).
//!
//! No usa ningún servicio de traducción: esas frases están hechas con un vocabulario pequeño y
//! muy repetido, así que se cambian por fragmentos conocidos, de lo más específico a lo más
//! general. Lo que no se reconozca se queda como estaba, para no inventar instrucciones.

/// Fragmentos en inglés y su versión en español, en el orden en que se aplican. Primero las
/// frases largas (algunas abren oración, con mayúscula), luego las teclas y los conectores.
const CAMBIOS: &[(&str, &str)] = &[
    // Cómo poner el celular en el modo (inicio de la instrucción).
    ("With the device powered off and the USB cable unplugged, hold ", "Con el celular apagado y el cable USB desconectado, mantén pulsado "),
    ("With the device powered off, hold ", "Con el celular apagado, mantén pulsado "),
    ("With the device powered off, ", "Con el celular apagado, "),
    ("With USB plugged in, hold ", "Con el cable USB conectado, mantén pulsado "),
    ("Reboot and immediately hold ", "Reinícialo y enseguida mantén pulsado "),
    ("On boot, press ", "Al encender, pulsa "),
    // Cláusulas que empiezan oración (van con mayúscula).
    ("Keep holding both buttons until the word \"FASTBOOT\" appears on the screen, then release", "Sigue pulsando los dos botones hasta que aparezca la palabra «FASTBOOT» en la pantalla y suéltalos"),
    ("Keep holding both buttons until the device vibrates, then release", "Sigue pulsando los dos botones hasta que el celular vibre y suéltalos"),
    ("Keep holding both buttons until the \"", "Sigue pulsando los dos botones hasta que aparezca el logotipo «"),
    ("Keep holding both buttons until the text \"", "Sigue pulsando los dos botones hasta que aparezca el texto «"),
    ("\" logo appears on the screen, then release", "» en la pantalla y suéltalos"),
    ("\" appears on the screen, then release", "» en la pantalla y suéltalos"),
    ("until the LG logo appears, then release Power for a second and hold it again until the recovery comes up", "hasta que aparezca el logotipo de LG; entonces suelta Encendido un segundo y vuelve a mantenerlo pulsado hasta que aparezca el modo de recuperación"),
    ("When the blue text appears, release the buttons", "Cuando aparezca el texto azul, suelta los botones"),
    ("When the screen lights up, release the buttons", "Cuando la pantalla se encienda, suelta los botones"),
    ("Then use the menu to select Recovery Mode", "Luego, en el menú, elige «Recovery Mode»"),
    ("On the next screen use Volume Down to scroll to recovery and then press Volume Up to select", "En la siguiente pantalla, baja con Bajar volumen hasta «recovery» y pulsa Subir volumen para elegir"),
    ("On the next screen use Volume Down to scroll and then press Volume Up to select", "En la siguiente pantalla, desplázate con Bajar volumen y pulsa Subir volumen para elegir"),
    ("Use the volume buttons to scroll to \"", "Usa los botones de volumen para ir a «"),
    ("\" and press Power to select", "» y pulsa Encendido para elegir"),
    ("The notification light should turn blue", "La luz de aviso debería ponerse azul"),
    // Cláusulas que van dentro de la oración (en minúscula).
    ("then select \"Recovery mode\" using Volume keys", "luego elige «Recovery mode» con los botones de volumen"),
    ("until the bootloader appears, then release the buttons", "hasta que aparezca el gestor de arranque y suelta los botones"),
    ("while the device is connected to a PC via USB cable", "con el celular conectado al computador por cable USB"),
    ("then connect USB cable to PC", "luego conecta el cable USB al computador"),
    ("then connect a USB cable", "luego conecta un cable USB"),
    ("and connect the USB cable", "y conecta el cable USB"),
    // Teclas y partes del celular.
    ("Volume Down", "Bajar volumen"),
    ("Volume Up", "Subir volumen"),
    ("Volume up", "Subir volumen"),
    ("Volume keys", "botones de volumen"),
    ("Power", "Encendido"),
    ("Home", "Inicio"),
    // Conectores sueltos que hayan quedado.
    (", then release", ", suéltalos"),
    (", then ", ", luego "),
    (" then ", " luego "),
    (" and ", " y "),
];

/// Devuelve la instrucción en español. Lo que no esté en la lista se conserva tal cual.
pub fn traducir(texto: &str) -> String {
    let mut s = texto.to_string();
    for (en, es) in CAMBIOS {
        if s.contains(en) {
            s = s.replace(en, es);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduce_las_frases_mas_comunes() {
        assert_eq!(
            traducir("With the device powered off, hold Volume Down + Power."),
            "Con el celular apagado, mantén pulsado Bajar volumen + Encendido."
        );
        assert_eq!(
            traducir("With the device powered off, hold Volume Down + Power. Then use the menu to select Recovery Mode."),
            "Con el celular apagado, mantén pulsado Bajar volumen + Encendido. Luego, en el menú, elige «Recovery Mode»."
        );
        // El nombre del logotipo (MI, POCO, Redmi…) se conserva.
        assert_eq!(
            traducir("With the device powered off, hold Volume Up + Power. Keep holding both buttons until the \"MI\" logo appears on the screen, then release."),
            "Con el celular apagado, mantén pulsado Subir volumen + Encendido. Sigue pulsando los dos botones hasta que aparezca el logotipo «MI» en la pantalla y suéltalos."
        );
        // Samsung con Bixby y combinación de tres teclas.
        assert_eq!(
            traducir("With the device powered off, hold Volume Up + Bixby + Power. When the blue text appears, release the buttons."),
            "Con el celular apagado, mantén pulsado Subir volumen + Bixby + Encendido. Cuando aparezca el texto azul, suelta los botones."
        );
        // LG, de varios pasos.
        assert_eq!(
            traducir("With the device powered off, hold Volume Down + Power until the LG logo appears, then release Power for a second and hold it again until the recovery comes up."),
            "Con el celular apagado, mantén pulsado Bajar volumen + Encendido hasta que aparezca el logotipo de LG; entonces suelta Encendido un segundo y vuelve a mantenerlo pulsado hasta que aparezca el modo de recuperación."
        );
    }

    #[test]
    fn no_deja_palabras_sueltas_en_las_frases_frecuentes() {
        // Las frases más usadas no deben dejar restos en inglés.
        for f in [
            "With the device powered off, hold Volume Down + Power.",
            "With the device powered off, hold Volume Down + Power. Keep holding both buttons until the word \"FASTBOOT\" appears on the screen, then release.",
            "With the device powered off, hold Volume Down + Power, then select \"Recovery mode\" using Volume keys.",
            "With the device powered off, hold Volume Up + Volume Down + Power.",
            "With the device powered off, hold Volume Up and connect the USB cable.",
            "Reboot and immediately hold Volume Up + Power while the device is connected to a PC via USB cable.",
        ] {
            let t = traducir(f);
            for palabra in ["Volume", "Power", "hold", "device", "button", "screen", "Keep", "USB cable to"] {
                assert!(!t.contains(palabra), "quedó «{palabra}» en: {t}");
            }
        }
    }
}
