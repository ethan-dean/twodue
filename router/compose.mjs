import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { buildSchema, parse, print, separateOperations, validate, visit } from 'graphql';
import { composeServices } from '@theguild/federation-composition';

const ID_LENGTH = 32;
const root = new URL('..', import.meta.url);
const isCheck = process.argv.includes('--check');
const isPrune = process.argv.includes('--prune');

const read = (path) => readFileSync(new URL(path, root), 'utf8');

const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const deliver = (path, text) => {
  if (!isCheck) writeFileSync(new URL(path, root), text);
  else if (read(path) !== text) fail(`${path} is stale, run node router/compose.mjs`);
};

const compose = () => {
  const services = ['identity', 'todos', 'lists', 'routines'].map((name) => ({
    name,
    url: `http://${name}/graphql`,
    typeDefs: parse(read(`docs/api/${name}.graphql`)),
  }));
  const result = composeServices(services);
  if (result.errors) fail(result.errors.map((error) => error.message).join('\n'));
  return result;
};

const undescribedPure = (source) =>
  visit(parse(source), {
    enter: (node) => (node.description ? { ...node, description: undefined } : undefined),
  });

const checkOperation = (schema, label, text) => {
  const errors = validate(schema, parse(text));
  if (errors.length > 0) fail(`${label}: ${errors.map((error) => error.message).join('\n')}`);
};

const operationsOf = (schema, path) => {
  const operations = {};
  for (const [name, document] of Object.entries(separateOperations(parse(read(path))))) {
    if (name === '') fail(`${path}: every operation needs a name`);
    const text = print(document);
    checkOperation(schema, `${path} ${name}`, text);
    const id = createHash('sha256').update(text).digest('hex').slice(0, ID_LENGTH);
    operations[name] = { id, text };
  }
  return operations;
};

const idsPure = (operations) =>
  Object.fromEntries(Object.entries(operations).map(([name, { id }]) => [name, id]));

const swiftPure = (operations) => {
  const cases = Object.entries(operations).map(([name, { id }]) => `    case ${name} = "${id}"\n`);
  return `enum Operation: String, Sendable {\n${cases.join('')}}\n`;
};

const jsonPure = (value) => `${JSON.stringify(value, null, 2)}\n`;

const { supergraphSdl, publicSdl } = compose();
const schema = buildSchema(publicSdl);
const web = operationsOf(schema, 'web/operations.graphql');
const mobile = operationsOf(schema, 'mobile/operations.graphql');
const kept = isPrune ? {} : JSON.parse(read('router/operations.json'));
for (const [id, text] of Object.entries(kept)) {
  checkOperation(schema, `router/operations.json ${id}, which older apps still send`, text);
}
const current = [web, mobile].flatMap(Object.values).map(({ id, text }) => [id, text]);
const listed = Object.entries({ ...kept, ...Object.fromEntries(current) }).sort(([a], [b]) =>
  a < b ? -1 : 1
);
deliver('router/supergraph.graphql', `${print(undescribedPure(supergraphSdl))}\n`);
deliver('router/operations.json', jsonPure(Object.fromEntries(listed)));
deliver('web/src/services/operations.json', jsonPure(idsPure(web)));
deliver('mobile/TwodueKit/Sources/TwodueKit/Api/Operation.swift', swiftPure(mobile));
