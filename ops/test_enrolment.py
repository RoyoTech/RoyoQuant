import unittest
from enrolment import build


class EnrolmentTest(unittest.TestCase):
    def test_graph(self):
        base = {'name': 'test', 'connections': {}, 'settings': {}, 'nodes': [
            {'name': 'POST', 'type': 'n8n-nodes-base.webhook', 'parameters': {'path': 'test'}},
            {'name': 'Response', 'type': 'n8n-nodes-base.respondToWebhook'}]}
        graph = build(base, {}, {}, 'owner@example.invalid', {})
        nodes = {n['name']: n for n in graph['nodes']}
        self.assertEqual(len(nodes), 11)
        self.assertEqual(nodes['POST']['parameters']['authentication'], 'headerAuth')
        self.assertEqual(base['nodes'][0]['parameters'], {'path': 'test'})
        self.assertEqual(graph['connections']['Nueva inscripción']['main'],
                         [[{'node': 'Solicitud recibida', 'type': 'main', 'index': 0}]])
        self.assertEqual(nodes['Nueva solicitud']['parameters']['sendTo'], 'owner@example.invalid')
        for n in nodes.values():
            if n['type'].endswith('.postgres'):
                self.assertNotIn('{{', n['parameters']['query'])
                self.assertIn('$1', n['parameters']['query'])


if __name__ == '__main__':
    unittest.main()
