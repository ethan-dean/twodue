import { readFileSync, writeFileSync } from 'node:fs';
import { parse, print, visit } from 'graphql';
import { composeServices } from '@theguild/federation-composition';

const root = new URL('..', import.meta.url);
const target = new URL('router/supergraph.graphql', root);
const services = ['identity', 'todos', 'lists', 'routines'].map((name) => ({
  name,
  url: `http://${name}/graphql`,
  typeDefs: parse(readFileSync(new URL(`docs/api/${name}.graphql`, root), 'utf8')),
}));
const result = composeServices(services);
if (result.errors) {
  console.error(result.errors.map((error) => error.message).join('\n'));
  process.exit(1);
}
const undescribed = visit(parse(result.supergraphSdl), {
  enter: (node) => (node.description ? { ...node, description: undefined } : undefined),
});
const supergraph = `${print(undescribed)}\n`;
if (process.argv.includes('--check')) {
  if (readFileSync(target, 'utf8') !== supergraph) {
    console.error('router/supergraph.graphql is stale, run node router/compose.mjs');
    process.exit(1);
  }
} else {
  writeFileSync(target, supergraph);
}
