# RoyoQuant — publicación estática en Dallas

El conector `royoquant-tunnel.service` usa el túnel remoto exclusivo `royoquant-dallas`. No editar `pe-dallas`. El token reside en `/etc/royoquant/tunnel` (root, 0600), no en Git. CNAME proxied de `royoquant.angelroyo.com` al túnel. Solo `/`, los dos SVG de la landing y los dos Markdown del curso se sirven por `127.0.0.1:18761`; resto del host 403, otros hosts 404. Métricas locales 18762.

Prueba: HTTPS 200 y hash del HTML publicado igual a Git; 403 para `/app`, `/api/health` y POST `/inscripcion`. Formulario solo para pruebas de loopback. Antes de abrirlo, validar antiabuso por visitante y cuota de correo. No habilitar rutas privadas sin Access y verificación de JWT en origen. Reversión: detener exclusivamente `royoquant-tunnel.service` y retirar únicamente el CNAME propio tras cotejar el destino. No alterar servicios ni rutas compartidas.
