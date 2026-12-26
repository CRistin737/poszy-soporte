// Poszy Soporte: pantalla principal y aviso de conectado.
// Versión modificada de RustDesk (AGPL-3.0), diciembre de 2026.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_hbb/models/server_model.dart';
import 'package:get/get.dart';
import 'package:provider/provider.dart';
import 'package:url_launcher/url_launcher.dart';
import 'package:window_manager/window_manager.dart';

const _kBrand = Color(0xFF0A5CFF);
const _kRed = Color(0xFFDC2626);
const _kGreen = Color(0xFF16A34A);
// El mismo número de la web (src/lib/support-contact.ts).
const _kWhatsApp = '18094998166';
const _kConsent = 'poszy-consent';
const _kSourceUrl =
    'https://github.com/CRistin737/poszy-soporte/tree/poszy/app';

/// Abre la app de WhatsApp con el mensaje; devuelve false si no está.
Future<bool> _openWhatsAppApp(String message) async {
  final app = Uri.parse(
      'whatsapp://send?phone=$_kWhatsApp&text=${Uri.encodeComponent(message)}');
  try {
    return await canLaunchUrl(app) && await launchUrl(app);
  } catch (e) {
    return false;
  }
}

/// Copia sin dejar rastro en el historial ni en la nube de Windows.
Future<bool> _copyPrivate(String text) async {
  if (await bind.mainGetCommon(key: 'poszy-copy:$text') == 'Y') return true;
  showToast('No se pudo copiar. Inténtalo otra vez.');
  return false;
}

/// Borra el portapapeles si todavía tiene la clave.
Future<void> _wipeClipboard(String secret) async {
  if (secret.isEmpty) return;
  final data = await Clipboard.getData(Clipboard.kTextPlain);
  if (data?.text?.contains(secret) ?? false) {
    await Clipboard.setData(const ClipboardData(text: ''));
  }
}

/// La web de WhatsApp queda en el historial: ahí nunca va una clave.
Future<void> _openWhatsAppWeb([String? message]) async {
  final query =
      message == null ? '' : '?text=${Uri.encodeComponent(message)}';
  await launchUrl(Uri.parse('https://wa.me/$_kWhatsApp$query'),
      mode: LaunchMode.externalApplication);
}

class PoszyHomePage extends StatefulWidget {
  const PoszyHomePage({Key? key}) : super(key: key);

  @override
  State<PoszyHomePage> createState() => _PoszyHomePageState();
}

class _PoszyHomePageState extends State<PoszyHomePage>
    with AutomaticKeepAliveClientMixin, WidgetsBindingObserver {
  // Mientras el mouse lo mueve alguien en remoto, la ventana no responde.
  final RxBool _block = false.obs;
  // Hasta saber lo contrario, hay alguien conectado.
  bool _connected = true;
  bool _paste = false;
  // La clave que pudo quedar en el portapapeles.
  String _copied = '';
  Timer? _wipeTimer;
  Timer? _timer;
  bool _busy = false;
  String _consent = bind.mainGetLocalOption(key: _kConsent);
  bool _installed = bind.mainIsInstalled();
  bool _unattended = false;
  bool _asking = false;
  bool _installFailed = false;
  int _waitingSeconds = 0;
  // Solo en memoria: se muestra una vez.
  String _key = '';
  bool _keySent = false;

  @override
  bool get wantKeepAlive => true;

  @override
  void initState() {
    super.initState();
    // Una instalación que no terminó vuelve a preguntar.
    if (!_installed && _consent == 'pending') _consent = '';
    imcomingOnlyHomeSize = const Size(420, 600);
    WidgetsBinding.instance.addPostFrameCallback(
        (_) => windowManager.setSize(getIncomingOnlyHomeSize()));
    _timer = Timer.periodic(const Duration(seconds: 1), (_) => _refresh());
    _refresh();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    super.didChangeAppLifecycleState(state);
    if (state == AppLifecycleState.resumed) {
      shouldBeBlocked(_block, null);
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _timer?.cancel();
    _wipeTimer?.cancel();
    _wipe();
    super.dispose();
  }

  Future<void> _setConsent(String value) async {
    await bind.mainSetLocalOption(key: _kConsent, value: value);
    _consent = value;
  }

  void _wipe() {
    _wipeTimer?.cancel();
    _wipeClipboard(_copied);
  }

  Future<bool> _copySecret(String text) async {
    if (!await _copyPrivate(text)) return false;
    _wipeTimer?.cancel();
    _wipeTimer = Timer(const Duration(seconds: 90), _wipe);
    return true;
  }

  Future<void> _refresh() async {
    if (_busy) return;
    _busy = true;
    try {
      await gFFI.serverModel.fetchID();
      _installed = bind.mainIsInstalled();
      _connected = await bind.mainGetCommon(key: 'poszy-connected') != 'N';
      if (_connected) _wipe();
      if (_consent == 'pending') {
        if (_installed) {
          final key = await bind.mainGetCommon(key: 'poszy-new-key');
          if (key.isNotEmpty) {
            // Fuera de las capturas antes de pintarla.
            await bind.mainGetCommon(key: 'poszy-hide');
            _key = key;
            _copied = key;
            _consent = 'yes';
          } else {
            _waitingSeconds++;
          }
        } else if (await bind.mainGetCommon(key: 'poszy-install-state') ==
            'failed') {
          _installFailed = true;
          await _setConsent('');
        }
      }
      _unattended = _installed &&
          await bind.mainGetCommon(key: 'permanent-password-set') == 'true';
    } catch (e) {
      _connected = true;
    } finally {
      _busy = false;
      if (mounted) setState(() {});
    }
  }

  Future<void> _allow() async {
    if (await bind.mainGetCommon(key: 'poszy-connected') != 'N') {
      showToast('Corta la conexión antes de dar el permiso.');
      return;
    }
    _asking = false;
    _installFailed = false;
    _waitingSeconds = 0;
    await _setConsent('pending');
    if (!_installed) {
      await bind.mainGetCommon(key: 'poszy-install');
    } else if (await bind.mainGetCommon(key: 'poszy-grant') != 'Y') {
      await _setConsent('no');
      showToast('No se dio el permiso.');
    }
    setState(() {});
  }

  Future<void> _notNow() async {
    _asking = false;
    await _setConsent('no');
    setState(() {});
  }

  Future<void> _revoke() async {
    if (await bind.mainGetCommon(key: 'poszy-revoke') != 'Y') {
      showToast('No se pudo quitar el permiso. Intenta otra vez.');
      return;
    }
    _consent = 'no';
    _unattended = false;
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    super.build(context);
    final Widget body;
    if (_key.isNotEmpty && _connected) {
      body = _column([
        const SizedBox(height: 80),
        _title('Hay alguien conectado'),
        _text('Corta la conexión para ver la clave.'),
      ]);
    } else if (_key.isNotEmpty) {
      body = _keyScreen();
    } else if (_consent == 'pending') {
      body = _waitingScreen();
    } else if (_asking ||
        _consent == '' ||
        (!_installed && _consent != 'no')) {
      body = _permissionScreen();
    } else {
      body = _mainScreen();
    }
    final page = Container(
      color: Theme.of(context).colorScheme.background,
      alignment: Alignment.topCenter,
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(28, 16, 28, 20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [body],
        ),
      ),
    );
    // `use: null`: el servidor no puede desactivar este bloqueo.
    return buildRemoteBlock(block: _block, mask: true, child: page);
  }

  Widget _column(List<Widget> children) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch, children: children);

  Widget _title(String text) => Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Text(text,
            style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w600)),
      );

  Widget _text(String text, {double size = 13.5, bool muted = true}) =>
      Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Text(text,
            style: TextStyle(
                fontSize: size,
                height: 1.45,
                color: muted ? Theme.of(context).hintColor : null)),
      );

  Widget _primary(String text, VoidCallback onPressed) => Padding(
        padding: const EdgeInsets.only(top: 8),
        child: ElevatedButton(
          style: ElevatedButton.styleFrom(
              backgroundColor: _kBrand,
              foregroundColor: Colors.white,
              minimumSize: const Size.fromHeight(44)),
          onPressed: onPressed,
          child: Text(text),
        ),
      );

  Widget _soft(String text, VoidCallback onPressed) => Padding(
        padding: const EdgeInsets.only(top: 8),
        child: OutlinedButton(
          style: OutlinedButton.styleFrom(
              minimumSize: const Size.fromHeight(44)),
          onPressed: onPressed,
          child: Text(text),
        ),
      );

  Widget _link(String text, VoidCallback onPressed, {Color? color}) =>
      TextButton(
        style: TextButton.styleFrom(foregroundColor: color),
        onPressed: onPressed,
        child: Text(text),
      );

  Widget _codeBox(String label, String shown,
          {String? copy, double size = 30, Future<bool> Function()? onCopy}) =>
      Container(
        margin: const EdgeInsets.only(bottom: 10),
        padding: const EdgeInsets.fromLTRB(16, 10, 8, 10),
        decoration: BoxDecoration(
            color: Theme.of(context).hintColor.withOpacity(0.08),
            borderRadius: BorderRadius.circular(12)),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(label,
              style: TextStyle(
                  fontSize: 12.5, color: Theme.of(context).hintColor)),
          Row(children: [
            Expanded(
              child: SelectableText(shown,
                  style:
                      TextStyle(fontSize: size, fontWeight: FontWeight.w600)),
            ),
            if (copy != null)
              IconButton(
                tooltip: 'Copiar',
                icon: const Icon(Icons.copy_rounded, size: 18),
                onPressed: () async {
                  if (onCopy != null) {
                    if (!await onCopy()) return;
                  } else {
                    Clipboard.setData(ClipboardData(text: copy));
                  }
                  showToast('Copiado');
                },
              ),
          ]),
        ]),
      );

  Widget _permissionScreen() {
    Widget item(IconData icon, String text) => Padding(
          padding: const EdgeInsets.only(bottom: 10),
          child: Row(children: [
            Icon(icon, size: 20, color: _kBrand),
            const SizedBox(width: 12),
            Expanded(child: Text(text, style: const TextStyle(fontSize: 13.5))),
          ]),
        );
    return _column([
      Align(alignment: Alignment.centerLeft, child: loadIcon(56)),
      const SizedBox(height: 12),
      _title('Permitir que Poszy entre a este equipo para darte soporte'),
      _text('Poszy podrá:'),
      item(Icons.desktop_windows_outlined,
          'Ver tu pantalla y usar el mouse y el teclado'),
      item(Icons.folder_outlined,
          'Ver y pasar archivos de esta computadora'),
      item(Icons.schedule_rounded,
          'Entrar aunque no estés frente a la computadora'),
      item(Icons.print_outlined, 'Reiniciar la computadora e imprimir'),
      _text(
          'Siempre que esté conectado vas a ver un aviso. No usa tu cámara ni tu micrófono. Puedes quitar el permiso cuando quieras.'),
      if (_installFailed)
        const Padding(
          padding: EdgeInsets.only(bottom: 10),
          child: Text(
              'No se instaló. Toca «Permitir» y responde «Sí» a Windows.',
              style: TextStyle(color: _kRed)),
        ),
      _primary('Permitir', _allow),
      const SizedBox(height: 4),
      _link('Ahora no', _notNow),
      _text(
          'Con «Ahora no», Poszy solo entra cuando tú le des tu código y tu clave.',
          size: 12),
      _text('Después Windows te pregunta si permites los cambios. Toca «Sí».',
          size: 12),
    ]);
  }

  Widget _waitingScreen() {
    final slow = _installed && _waitingSeconds > 45;
    return _column([
      const SizedBox(height: 80),
      _title(_installed ? 'Preparando tu clave…' : 'Instalando…'),
      if (!slow) const LinearProgressIndicator(),
      if (slow) ...[
        _text(
            'Está tardando más de lo normal. Reinicia la computadora y abre Poszy Soporte otra vez.'),
        _soft('Volver', () async {
          await _setConsent('no');
          setState(() {});
        }),
      ],
    ]);
  }

  Widget _keyScreen() {
    final id = gFFI.serverModel.serverId.text;
    final message = 'Hola Poszy. Mi código es $id y mi clave es $_key.';
    return _column([
      _title('Envía esta clave a Poszy'),
      _text(
          'Con ella podremos ayudarte cuando lo necesites. Se muestra una sola vez.'),
      _codeBox('Tu código', id),
      _codeBox('Clave de este equipo', _key,
          copy: _key, size: 22, onCopy: () => _copySecret(_key)),
      _primary('Enviar por WhatsApp', () async {
        final opened = await _openWhatsAppApp(message);
        if (!opened) {
          if (!await _copySecret(message)) return;
          await _openWhatsAppWeb();
        }
        setState(() {
          _keySent = true;
          _paste = !opened;
        });
      }),
      if (_keySent) ...[
        const SizedBox(height: 10),
        _text(
            _paste
                ? 'Pega el mensaje en el chat (Ctrl + V) y envíalo:'
                : 'Se abre WhatsApp con este mensaje ya escrito:',
            muted: !_paste),
        _text(message, muted: false),
        _soft('Ya la envié', () {
          _wipe();
          // Se vuelve a mostrar en las capturas cuando la clave ya no está pintada.
          WidgetsBinding.instance.addPostFrameCallback(
              (_) => bind.mainGetCommon(key: 'poszy-show'));
          setState(() {
            _key = '';
            _keySent = false;
          });
        }),
      ],
    ]);
  }

  Widget _mainScreen() {
    final id = gFFI.serverModel.serverId.text;
    final password = gFFI.serverModel.serverPasswd.text;
    final shownPassword = password.length == 6
        ? '${password.substring(0, 3)} ${password.substring(3)}'
        : password;
    final offline = gFFI.serverModel.connectStatus == -1;
    final Color dot;
    final String status;
    if (offline) {
      dot = _kRed;
      status = 'Sin internet. Revisa tu conexión.';
    } else if (gFFI.serverModel.connectStatus == 0) {
      dot = Colors.orange;
      status = 'Conectando…';
    } else if (_unattended) {
      dot = _kGreen;
      status = 'Listo para recibir soporte';
    } else {
      dot = Colors.grey;
      status = 'Solo entra con tu código y tu clave';
    }
    return _column([
      Padding(
        padding: const EdgeInsets.only(bottom: 14),
        child: Row(children: [
          Icon(Icons.circle, size: 10, color: dot),
          const SizedBox(width: 8),
          Expanded(
              child: Text(status,
                  style: TextStyle(
                      fontWeight: FontWeight.w600,
                      color: offline ? _kRed : null))),
        ]),
      ),
      _codeBox('Tu código', id, copy: id.replaceAll(' ', '')),
      // Con alguien conectado la clave no se enseña.
      _codeBox('Clave de esta vez', _connected ? '—' : shownPassword,
          copy: _connected ? null : password, size: 24),
      _text('Dáselos solo a Poszy.'),
      if (offline) _soft('Reintentar', () => _refresh()),
      if (!_unattended)
        _soft('Permitir que entre cuando lo necesite',
            () => setState(() => _asking = true)),
      _primary('Escribir a Poszy por WhatsApp', () async {
        final message = 'Hola Poszy, necesito ayuda. Mi código es $id.';
        if (!await _openWhatsAppApp(message)) {
          await _openWhatsAppWeb(message);
        }
      }),
      const SizedBox(height: 16),
      Row(children: [
        if (_unattended) _link('Quitar el permiso', _revoke, color: _kRed),
        const Spacer(),
        _link('Acerca de', _about, color: Theme.of(context).hintColor),
      ]),
    ]);
  }

  Future<void> _about() async {
    final version = await bind.mainGetVersion();
    if (!mounted) return;
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Poszy Soporte'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Versión modificada de RustDesk $version (diciembre de 2026). '
                'Se distribuye bajo la licencia AGPL-3.0, sin garantía.\n\n'
                'Copyright © Purslane Tech Pte. Ltd. y colaboradores.\n'
                'Cambios: Poszy.\n'),
            InkWell(
              onTap: () => launchUrl(Uri.parse(_kSourceUrl),
                  mode: LaunchMode.externalApplication),
              child: const Text('https://github.com/CRistin737/poszy-soporte',
                  style: TextStyle(
                      color: _kBrand, decoration: TextDecoration.underline)),
            ),
          ],
        ),
        actions: [
          TextButton(
              onPressed: () => Navigator.of(context).pop(),
              child: const Text('Cerrar')),
        ],
      ),
    );
  }
}

/// El aviso: siempre arriba mientras haya alguien conectado.
class PoszyConnectedPill extends StatefulWidget {
  const PoszyConnectedPill({Key? key}) : super(key: key);

  @override
  State<PoszyConnectedPill> createState() => _PoszyConnectedPillState();
}

class _PoszyConnectedPillState extends State<PoszyConnectedPill>
    with WindowListener {
  @override
  void initState() {
    super.initState();
    windowManager.addListener(this);
    gFFI.chatModel.isConnManager = true;
    gFFI.serverModel.updateClientState();
  }

  @override
  void dispose() {
    windowManager.removeListener(this);
    super.dispose();
  }

  @override
  void onWindowMinimize() async {
    // Visible (opacidad 1) significa que hay una conexión: no se minimiza.
    if (await windowManager.getOpacity() == 1) {
      await windowManager.restore();
    }
  }

  @override
  Widget build(BuildContext context) {
    return Consumer<ServerModel>(builder: (context, model, _) {
      final active = model.clients
          .where((c) => c.authorized && !c.disconnected)
          .toList();
      // Fija arriba a la derecha: no se puede arrastrar fuera de la vista.
      return Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: Row(children: [
            const Icon(Icons.circle, size: 10, color: _kGreen),
            const SizedBox(width: 8),
            const Expanded(
                child: Text('Poszy está conectado',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 13))),
            TextButton(
              style: TextButton.styleFrom(foregroundColor: _kRed),
              onPressed: () {
                for (final c in active) {
                  bind.cmCloseConnection(connId: c.id);
                }
              },
              child: const Text('Cortar'),
            ),
          ]),
      );
    });
  }
}
