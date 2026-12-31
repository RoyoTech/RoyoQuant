"""Build the n8n update in memory; never serialize credentials or owner data to Git."""
from copy import deepcopy
from uuid import uuid4

VALIDATE = r'''const b = $input.first().json.body;
const clean = v => typeof v === 'string' && v.trim().length > 0 && v.length <= 120 && !/[\x00-\x1f\x7f]/.test(v);
if (!b || b.source !== 'royoquant' || b.consent !== true || !clean(b.name) || !clean(b.level)
    || typeof b.email !== 'string' || b.email.length > 254
    || !/^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,63}$/.test(b.email)) {
  return [{json:{valid:false}}];
}
return [{json:{valid:true, name:b.name.trim(), email:b.email.toLowerCase(), level:b.level.trim(), consent:true, source:'royoquant'}}];'''


def build(original, pg, gmail, owner, header):
    flow = deepcopy({k: original[k] for k in ('name', 'nodes', 'connections', 'settings')})
    hook, reply = flow['nodes']
    if hook['type'] != 'n8n-nodes-base.webhook' or reply['type'] != 'n8n-nodes-base.respondToWebhook':
        raise ValueError('Unexpected baseline')
    hook['parameters'].update(responseMode='responseNode', authentication='headerAuth')
    hook['credentials'] = {'httpHeaderAuth': header}
    hook['position'] = [0, 0]
    reply['position'] = [920, -100]
    reply['parameters'] = {'respondWith': 'noData', 'options': {'responseCode': 204}}
    flow['connections'] = {}

    def node(name, kind, version, x, y, params, **extra):
        flow['nodes'].append(dict(id=str(uuid4()), name=name, type='n8n-nodes-base.' + kind,
                                  typeVersion=version, position=[x, y], parameters=params, **extra))
        return name

    def link(start, *ends):
        flow['connections'][start] = {'main': [[{'node': end, 'type': 'main', 'index': 0}] for end in ends]}

    def branch(name, key, x, y):
        return node(name, 'if', 2.2, x, y, {'conditions': {
            'options': {'caseSensitive': True, 'typeValidation': 'strict', 'version': 2},
            'conditions': [{'id': str(uuid4()), 'leftValue': '={{ $json.' + key + ' }}',
                            'rightValue': '', 'operator': {'type': 'boolean', 'operation': 'true', 'singleValue': True}}],
            'combinator': 'and'}, 'options': {}})

    def sql(name, x, y, query, args):
        return node(name, 'postgres', 2.6, x, y, {'operation': 'executeQuery', 'query': query,
                    'options': {'queryReplacement': '={{ [' + args + '] }}'}}, credentials={'postgres': pg})

    validate = node('Validar', 'code', 2, 220, 0, {'jsCode': VALIDATE})
    valid = branch('Consentimiento y datos válidos', 'valid', 450, 0)
    bad = node('Rechazar', 'respondToWebhook', 1.5, 690, 150,
               {'respondWith': 'noData', 'options': {'responseCode': 400}})
    save = sql('Inscribir sin duplicar', 690, -100, 'SELECT course.register($1::jsonb) AS created',
               'JSON.stringify($json)')
    fresh = branch('Nueva inscripción', 'created', 1150, -100)
    link(hook['name'], validate)
    link(validate, valid)
    link(valid, save, bad)
    link(save, reply['name'])
    link(reply['name'], fresh)
    address = "$('Validar').first().json.email"
    previous = fresh
    for customer, x in [(True, 1390), (False, 1870)]:
        title = 'Solicitud recibida' if customer else 'Nueva solicitud'
        subject = "={{ ($('Validar').first().json.name === 'TEST RoyoQuant' ? '[PRUEBA] ' : '') + 'RoyoQuant · " + title + "' }}"
        message = ('Recibimos tu solicitud para la formación de RoyoQuant. Esto no reserva una plaza. '
                   'Si no solicitaste información, puedes ignorar este mensaje.' if customer else
                   "=Nombre: {{ $('Validar').first().json.name }}\nCorreo: {{ $('Validar').first().json.email }}\nNivel: {{ $('Validar').first().json.level }}")
        send = node(title, 'gmail', 2.1, x, -200, {'resource': 'message', 'operation': 'send',
                    'sendTo': '={{ ' + address + ' }}' if customer else owner, 'subject': subject,
                    'emailType': 'text', 'message': message, 'options': {'appendAttribution': False}},
                    credentials={'gmailOAuth2': gmail}, onError='continueRegularOutput')
        status = sql('Registrar ' + ('confirmación' if customer else 'aviso'), x + 240, -200,
                     'SELECT course.delivery($1::text, $2::boolean, $3::boolean) AS recorded',
                     address + ', ' + str(customer).lower() + ', !!$json.id && !$json.error')
        link(previous, send)
        link(send, status)
        previous = status
    return flow
