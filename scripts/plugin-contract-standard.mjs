// What the contract is written in: OpenRPC 1.3, with its schemas in JSON Schema draft-07.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import Ajv from "ajv";

const JSON_SCHEMA = "https://meta.open-rpc.org/json-schema";
const LOOSE = { strict: false, allErrors: true, validateFormats: false };

function published(name) {
  const text = readFileSync(fileURLToPath(new URL(`fixtures/openrpc/${name}`, import.meta.url)), "utf8");
  const { $schema: _, ...schema } = JSON.parse(text.replaceAll(/"https:\/\/meta\.json-schema\.tools\/?(#[^"]*)?"/g, `"${JSON_SCHEMA}$1"`));
  return schema;
}

let openrpc;
const heldToOpenRpc = () => {
  openrpc ??= new Ajv({ ...LOOSE, validateSchema: false }).addSchema({ ...published("json-schema.json"), $id: JSON_SCHEMA }).compile(published("openrpc-1.3.json"));
  return openrpc;
};

// OpenRPC asks for none of them, so what is not there is not looked at.
const schemasIn = ({ methods, components }) =>
  [
    ...Object.entries(components?.schemas ?? {}).map(([name, one]) => [`/components/schemas/${name}`, one]),
    ...methods.flatMap((method, at) => [
      ...method.params.map(({ schema }, nth) => [`/methods/${at}/params/${nth}/schema`, schema]),
      [`/methods/${at}/result/schema`, method.result?.schema],
      [`/methods/${at}/x-tisty-args`, method["x-tisty-args"]],
    ]),
  ].filter(([, schema]) => schema !== undefined);

/** Each place where a contract is not what its standards say, and nothing when it holds to them. */
export function straysIn(contract) {
  const where = (path) => {
    const method = contract.methods?.[/^\/methods\/(\d+)/.exec(path)?.[1]]?.name;
    return `the contract ${contract.info?.version}, ${path || "/"}${method ? ` (${method})` : ""}`;
  };
  const said = (errors, at = "") => errors.map((one) => `${where(at + one.instancePath)}: ${one.message}`);
  const holds = heldToOpenRpc();
  if (!holds(contract)) return [...new Set(said(holds.errors))];
  const draft07 = new Ajv(LOOSE);
  return schemasIn(contract).flatMap(([at, schema]) => (draft07.validateSchema(schema) ? [] : said(draft07.errors, at)));
}
