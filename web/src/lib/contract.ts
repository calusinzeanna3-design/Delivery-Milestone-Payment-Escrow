import {
  Account,
  Address,
  BASE_FEE,
  Contract,
  nativeToScVal,
  rpc,
  scValToNative,
  TransactionBuilder,
  xdr,
} from '@stellar/stellar-sdk';
import {
  ESCROW_CONTRACT_ID,
  NETWORK_PASSPHRASE,
  server,
} from './stellar';
import { pollTransaction, submitSignedXDR } from './payment';

const READ_SOURCE = 'GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5';
export const TOKEN_DECIMALS = 7;

export type DeliveryStatus =
  | 'Created'
  | 'Funded'
  | 'PickedUp'
  | 'InTransit'
  | 'DeliveredPendingConfirmation'
  | 'Released'
  | 'Refunded';

export type Milestone = 'PickedUp' | 'InTransit' | 'Delivered';

export interface Delivery {
  id: bigint;
  business: string;
  courier: string;
  customer: string;
  verifier: string | null;
  token: string;
  amount: bigint;
  status: DeliveryStatus;
  createdAt: bigint;
  pickupDeadline: bigint;
  deliveryDeadline: bigint;
  refundAfter: bigint;
  metadataHash: string;
  latestEvidenceHash: string | null;
  fundedAt: bigint | null;
  releasedAt: bigint | null;
  refundedAt: bigint | null;
}

export interface CreateDeliveryInput {
  business: string;
  courier: string;
  customer: string;
  verifier?: string;
  amount: bigint;
  pickupDeadline: bigint;
  deliveryDeadline: bigint;
  refundAfter: bigint;
  metadataHash: Uint8Array;
}

export interface TransactionResult {
  hash: string;
  returnValue: unknown;
}

export function contractConfigured(): boolean {
  return Boolean(ESCROW_CONTRACT_ID);
}

export function parseTokenAmount(value: string): bigint {
  const normalized = value.trim();
  if (!/^\d+(\.\d{0,7})?$/.test(normalized)) {
    throw new Error('Enter a positive amount with at most 7 decimal places.');
  }
  const [whole, fraction = ''] = normalized.split('.');
  const amount =
    BigInt(whole) * 10n ** BigInt(TOKEN_DECIMALS) +
    BigInt(fraction.padEnd(TOKEN_DECIMALS, '0'));
  if (amount <= 0n) throw new Error('Amount must be greater than zero.');
  return amount;
}

export function formatTokenAmount(amount: bigint): string {
  const scale = 10n ** BigInt(TOKEN_DECIMALS);
  const whole = amount / scale;
  const fraction = (amount % scale)
    .toString()
    .padStart(TOKEN_DECIMALS, '0')
    .replace(/0+$/, '');
  return fraction ? `${whole}.${fraction}` : whole.toString();
}

export async function sha256Bytes(value: string): Promise<Uint8Array> {
  const bytes = new TextEncoder().encode(value);
  return new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
}

export function bytesToHex(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

function address(value: string): xdr.ScVal {
  return new Address(value).toScVal();
}

function optionalAddress(value?: string): xdr.ScVal {
  return value ? address(value) : xdr.ScVal.scvVoid();
}

function bytes(value: Uint8Array): xdr.ScVal {
  return nativeToScVal(value, { type: 'bytes' });
}

function enumValue(value: string): xdr.ScVal {
  return xdr.ScVal.scvVec([nativeToScVal(value, { type: 'symbol' })]);
}

function u64(value: bigint): xdr.ScVal {
  return nativeToScVal(value, { type: 'u64' });
}

function i128(value: bigint): xdr.ScVal {
  return nativeToScVal(value, { type: 'i128' });
}

async function buildInvocation(
  sourceAddress: string,
  method: string,
  args: xdr.ScVal[],
): Promise<string> {
  if (!ESCROW_CONTRACT_ID) {
    throw new Error('Escrow contract is not configured.');
  }

  const source = await server.getAccount(sourceAddress);
  const contract = new Contract(ESCROW_CONTRACT_ID);
  const transaction = new TransactionBuilder(source, {
    fee: BASE_FEE,
    networkPassphrase: NETWORK_PASSPHRASE,
  })
    .addOperation(contract.call(method, ...args))
    .setTimeout(60)
    .build();

  const simulation = await server.simulateTransaction(transaction);
  if (!rpc.Api.isSimulationSuccess(simulation)) {
    throw new Error(`Simulation failed: ${simulation.error}`);
  }

  return rpc.assembleTransaction(transaction, simulation).build().toXDR();
}

export async function executeInvocation(
  xdrValue: string,
  signer: string,
): Promise<TransactionResult> {
  const freighter = await import('@stellar/freighter-api');
  const signed = await freighter.signTransaction(xdrValue, {
    networkPassphrase: NETWORK_PASSPHRASE,
    address: signer,
  });
  if (signed.error) {
    throw new Error(
      typeof signed.error === 'string' ? signed.error : 'Signing was rejected',
    );
  }

  const hash = await submitSignedXDR(signed.signedTxXdr);
  const response = await pollTransaction(hash);
  return {
    hash,
    returnValue: response.returnValue
      ? scValToNative(response.returnValue)
      : undefined,
  };
}

export function buildCreateDeliveryXdr(
  sourceAddress: string,
  input: CreateDeliveryInput,
): Promise<string> {
  return buildInvocation(sourceAddress, 'create_delivery', [
    address(input.business),
    address(input.courier),
    address(input.customer),
    optionalAddress(input.verifier),
    i128(input.amount),
    u64(input.pickupDeadline),
    u64(input.deliveryDeadline),
    u64(input.refundAfter),
    bytes(input.metadataHash),
  ]);
}

export function buildFundXdr(
  sourceAddress: string,
  deliveryId: bigint,
): Promise<string> {
  return buildInvocation(sourceAddress, 'fund', [
    u64(deliveryId),
    address(sourceAddress),
  ]);
}

export function buildMilestoneXdr(
  sourceAddress: string,
  deliveryId: bigint,
  milestone: Milestone,
  evidenceHash: Uint8Array,
): Promise<string> {
  return buildInvocation(sourceAddress, 'update_milestone', [
    u64(deliveryId),
    address(sourceAddress),
    enumValue(milestone),
    bytes(evidenceHash),
  ]);
}

export function buildReleaseXdr(
  sourceAddress: string,
  deliveryId: bigint,
): Promise<string> {
  return buildInvocation(sourceAddress, 'release', [
    u64(deliveryId),
    address(sourceAddress),
  ]);
}

export function buildRefundXdr(
  sourceAddress: string,
  deliveryId: bigint,
): Promise<string> {
  return buildInvocation(sourceAddress, 'refund', [
    u64(deliveryId),
    address(sourceAddress),
  ]);
}

export async function readDelivery(deliveryId: bigint): Promise<Delivery> {
  if (!ESCROW_CONTRACT_ID) {
    throw new Error('Escrow contract is not configured.');
  }

  const contract = new Contract(ESCROW_CONTRACT_ID);
  const source = new Account(READ_SOURCE, '0');
  const transaction = new TransactionBuilder(source, {
    fee: BASE_FEE,
    networkPassphrase: NETWORK_PASSPHRASE,
  })
    .addOperation(contract.call('get_delivery', u64(deliveryId)))
    .setTimeout(30)
    .build();

  const simulation = await server.simulateTransaction(transaction);
  if (!rpc.Api.isSimulationSuccess(simulation) || !simulation.result) {
    throw new Error('Delivery was not found or contract simulation failed.');
  }

  return normalizeDelivery(scValToNative(simulation.result.retval));
}

function normalizeDelivery(raw: Record<string, unknown>): Delivery {
  return {
    id: BigInt(raw.id as bigint),
    business: String(raw.business),
    courier: String(raw.courier),
    customer: String(raw.customer),
    verifier: raw.verifier ? String(raw.verifier) : null,
    token: String(raw.token),
    amount: BigInt(raw.amount as bigint),
    status: normalizeEnum(raw.status) as DeliveryStatus,
    createdAt: BigInt(raw.created_at as bigint),
    pickupDeadline: BigInt(raw.pickup_deadline as bigint),
    deliveryDeadline: BigInt(raw.delivery_deadline as bigint),
    refundAfter: BigInt(raw.refund_after as bigint),
    metadataHash: normalizeBytes(raw.metadata_hash),
    latestEvidenceHash: raw.latest_evidence_hash
      ? normalizeBytes(raw.latest_evidence_hash)
      : null,
    fundedAt: optionalBigInt(raw.funded_at),
    releasedAt: optionalBigInt(raw.released_at),
    refundedAt: optionalBigInt(raw.refunded_at),
  };
}

function normalizeEnum(value: unknown): string {
  if (typeof value === 'string') return value;
  if (Array.isArray(value)) return String(value[0]);
  if (value && typeof value === 'object' && 'tag' in value) {
    return String((value as { tag: unknown }).tag);
  }
  throw new Error('Unexpected contract enum value.');
}

function normalizeBytes(value: unknown): string {
  if (value instanceof Uint8Array) return bytesToHex(value);
  return String(value);
}

function optionalBigInt(value: unknown): bigint | null {
  return value === null || value === undefined ? null : BigInt(value as bigint);
}
