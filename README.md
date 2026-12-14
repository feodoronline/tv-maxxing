# TV_MAXXING

Herramienta de código abierto para dejar un televisor Sony BRAVIA con Android TV limpio,
rápido y con buen aspecto (en desarrollo, ver [PLAN.md](PLAN.md)):

- **`bravia-maxx`**: programa de línea de comandos que encuentra la TV, desactiva de forma
  reversible rastreo, anuncios y apps inútiles, y lo deshace todo si hace falta.
- **Maxx Launcher**: pantalla de inicio ligera con estética tipo Apple TV.
- **Skill de Claude**: para que Claude te guíe en el proceso.

Mientras tanto, los scripts de `tools/bravia/` hacen la limpieza básica.

> TV_MAXXING no tiene relación con Sony. "BRAVIA" se usa solo para indicar con qué televisores funciona.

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
