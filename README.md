# TV_MAXXING

Herramientas para dejar un televisor Android TV limpio, rápido y con buen aspecto:

- **`tools/bravia/`**: desactiva (de forma reversible) rastreo, anuncios y apps inútiles en
  televisores Sony BRAVIA con Android TV, y acelera las animaciones.
- **`launcher/`**: un launcher propio, ligero y con estética tipo Apple TV (en desarrollo,
  ver [PLAN.md](PLAN.md)).

## Limpiar una BRAVIA

1. En la TV: Ajustes → Preferencias del dispositivo → Información → pulsa 7 veces en *Compilación*.
2. Opciones para desarrolladores → activa *Depuración USB*.
3. En el ordenador, con `adb` instalado:

```bash
./tools/bravia/debloat.sh <ip-de-la-tv>
```

Acepta el aviso "Permitir depuración" en la TV. Para deshacerlo todo:

```bash
./tools/bravia/restore.sh <ip-de-la-tv>
```

> La lista incluye el launcher de Google. Instala antes otro launcher (por ejemplo, el de este
> repo o Projectivy) o quita esa línea de `disabled-packages.txt`.
