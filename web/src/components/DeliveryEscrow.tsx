'use client';

import { useCallback, useState } from 'react';
import {
  buildCreateDeliveryXdr,
  buildFundXdr,
  buildMilestoneXdr,
  buildRefundXdr,
  buildReleaseXdr,
  bytesToHex,
  contractConfigured,
  executeInvocation,
  formatTokenAmount,
  parseTokenAmount,
  readDelivery,
  sha256Bytes,
  type Delivery,
  type Milestone,
} from '@/lib/contract';
import { PAYMENT_ASSET } from '@/lib/stellar';

interface Props {
  publicKey: string | null;
  onBalanceChange: () => void;
}

type BusyAction =
  | 'create'
  | 'fund'
  | 'pickup'
  | 'transit'
  | 'deliver'
  | 'release'
  | 'refund'
  | null;

function toUnixSeconds(value: string): bigint {
  const milliseconds = new Date(value).getTime();
  if (!Number.isFinite(milliseconds)) throw new Error('Enter valid deadlines.');
  return BigInt(Math.floor(milliseconds / 1000));
}

function formatDate(timestamp: bigint): string {
  return new Date(Number(timestamp) * 1000).toLocaleString();
}

function shortAddress(value: string): string {
  return `${value.slice(0, 6)}...${value.slice(-6)}`;
}

export default function DeliveryEscrow({ publicKey, onBalanceChange }: Props) {
  const configured = contractConfigured();

  const [courier, setCourier] = useState('');
  const [customer, setCustomer] = useState('');
  const [verifier, setVerifier] = useState('');
  const [amount, setAmount] = useState('10');
  const [metadata, setMetadata] = useState('Order reference and delivery terms');
  const [pickupDeadline, setPickupDeadline] = useState('');
  const [deliveryDeadline, setDeliveryDeadline] = useState('');
  const [refundAfter, setRefundAfter] = useState('');
  const [deliveryId, setDeliveryId] = useState('');
  const [delivery, setDelivery] = useState<Delivery | null>(null);
  const [evidence, setEvidence] = useState('');
  const [busy, setBusy] = useState<BusyAction>(null);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');

  const refresh = useCallback(async () => {
    if (!deliveryId) return;
    setError('');
    try {
      setDelivery(await readDelivery(BigInt(deliveryId)));
    } catch (caught) {
      setDelivery(null);
      setError(caught instanceof Error ? caught.message : 'Could not load delivery');
    }
  }, [deliveryId]);

  const run = async (
    action: BusyAction,
    build: () => Promise<string>,
    successMessage: string,
  ) => {
    if (!publicKey || !action) return;
    setBusy(action);
    setMessage('');
    setError('');
    try {
      const result = await executeInvocation(await build(), publicKey);
      setMessage(`${successMessage} Transaction: ${result.hash}`);
      if (action === 'create' && result.returnValue !== undefined) {
        const createdId = String(result.returnValue);
        setDeliveryId(createdId);
        setDelivery(await readDelivery(BigInt(createdId)));
      } else {
        await refresh();
      }
      onBalanceChange();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Transaction failed');
    } finally {
      setBusy(null);
    }
  };

  const create = async () => {
    if (!publicKey) return;
    try {
      const metadataHash = await sha256Bytes(metadata);
      await run(
        'create',
        () =>
          buildCreateDeliveryXdr(publicKey, {
            business: publicKey,
            courier,
            customer,
            verifier: verifier || undefined,
            amount: parseTokenAmount(amount),
            pickupDeadline: toUnixSeconds(pickupDeadline),
            deliveryDeadline: toUnixSeconds(deliveryDeadline),
            refundAfter: toUnixSeconds(refundAfter),
            metadataHash,
          }),
        `Delivery created. Metadata hash: ${bytesToHex(metadataHash)}`,
      );
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Invalid delivery details');
    }
  };

  const milestone = async (value: Milestone, action: BusyAction) => {
    if (!publicKey) return;
    const evidenceHash = await sha256Bytes(evidence || `${value}:${Date.now()}`);
    await run(
      action,
      () =>
        buildMilestoneXdr(
          publicKey,
          BigInt(deliveryId),
          value,
          evidenceHash,
        ),
      `${value} recorded.`,
    );
  };

  if (!configured) {
    return (
      <section className="mt-6 rounded-xl border border-dashed border-amber-300 bg-amber-50 p-6">
        <h2 className="text-lg font-semibold text-amber-950">
          Delivery escrow is not deployed
        </h2>
        <p className="mt-2 text-sm text-amber-800">
          Run <code>.\scripts\deploy.ps1</code>, then restart the frontend.
        </p>
      </section>
    );
  }

  return (
    <div className="mt-6 space-y-6">
      <section className="rounded-xl border border-gray-200 bg-white p-6 shadow-sm">
        <div className="mb-5">
          <p className="text-xs font-semibold uppercase tracking-wider text-indigo-600">
            Business workflow
          </p>
          <h2 className="text-xl font-semibold text-gray-950">
            Create a delivery escrow
          </h2>
          <p className="text-sm text-gray-500">
            Payment asset: {PAYMENT_ASSET}. The connected wallet becomes the business.
          </p>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Courier address" value={courier} onChange={setCourier} />
          <Field label="Customer address" value={customer} onChange={setCustomer} />
          <Field
            label="Verifier address (optional)"
            value={verifier}
            onChange={setVerifier}
          />
          <Field
            label={`Escrow amount (${PAYMENT_ASSET})`}
            value={amount}
            onChange={setAmount}
            type="number"
          />
          <Field
            label="Pickup deadline"
            value={pickupDeadline}
            onChange={setPickupDeadline}
            type="datetime-local"
          />
          <Field
            label="Delivery deadline"
            value={deliveryDeadline}
            onChange={setDeliveryDeadline}
            type="datetime-local"
          />
          <Field
            label="Refund available after"
            value={refundAfter}
            onChange={setRefundAfter}
            type="datetime-local"
          />
          <label className="sm:col-span-2">
            <span className="mb-1 block text-sm font-medium text-gray-700">
              Private metadata to hash
            </span>
            <textarea
              value={metadata}
              onChange={(event) => setMetadata(event.target.value)}
              className="min-h-24 w-full rounded-lg border border-gray-300 px-3 py-2 text-gray-950"
            />
          </label>
        </div>

        <button
          onClick={create}
          disabled={
            !publicKey ||
            busy !== null ||
            !courier ||
            !customer ||
            !amount ||
            !metadata ||
            !pickupDeadline ||
            !deliveryDeadline ||
            !refundAfter
          }
          className="mt-5 rounded-lg bg-indigo-600 px-4 py-2.5 font-medium text-white hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-50"
        >
          {busy === 'create' ? 'Creating and confirming...' : 'Create delivery'}
        </button>
      </section>

      <section className="rounded-xl border border-gray-200 bg-white p-6 shadow-sm">
        <div className="flex flex-wrap items-end gap-3">
          <label className="min-w-48 flex-1">
            <span className="mb-1 block text-sm font-medium text-gray-700">
              Delivery ID
            </span>
            <input
              type="number"
              min="1"
              value={deliveryId}
              onChange={(event) => setDeliveryId(event.target.value)}
              className="w-full rounded-lg border border-gray-300 px-3 py-2 text-gray-950"
            />
          </label>
          <button
            onClick={() => void refresh()}
            disabled={!deliveryId || busy !== null}
            className="rounded-lg border border-gray-300 px-4 py-2 text-gray-700 hover:bg-gray-50 disabled:opacity-50"
          >
            Load delivery
          </button>
        </div>

        {delivery && (
          <div className="mt-6">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <p className="text-sm text-gray-500">Delivery #{delivery.id.toString()}</p>
                <h2 className="text-xl font-semibold text-gray-950">
                  {delivery.status}
                </h2>
              </div>
              <p className="rounded-full bg-indigo-50 px-3 py-1 text-sm font-medium text-indigo-700">
                {formatTokenAmount(delivery.amount)} {PAYMENT_ASSET}
              </p>
            </div>

            <dl className="mt-5 grid gap-3 text-sm sm:grid-cols-2">
              <Detail label="Business" value={shortAddress(delivery.business)} />
              <Detail label="Courier" value={shortAddress(delivery.courier)} />
              <Detail label="Customer" value={shortAddress(delivery.customer)} />
              <Detail
                label="Verifier"
                value={delivery.verifier ? shortAddress(delivery.verifier) : 'None'}
              />
              <Detail
                label="Pickup deadline"
                value={formatDate(delivery.pickupDeadline)}
              />
              <Detail
                label="Refund after"
                value={formatDate(delivery.refundAfter)}
              />
            </dl>

            <label className="mt-5 block">
              <span className="mb-1 block text-sm font-medium text-gray-700">
                Milestone evidence to hash
              </span>
              <textarea
                value={evidence}
                onChange={(event) => setEvidence(event.target.value)}
                placeholder="Pickup receipt, GPS reference, or delivery confirmation reference"
                className="min-h-20 w-full rounded-lg border border-gray-300 px-3 py-2 text-gray-950"
              />
            </label>

            <div className="mt-4 flex flex-wrap gap-2">
              {delivery.status === 'Created' && (
                <ActionButton
                  label="Fund escrow"
                  busy={busy === 'fund'}
                  disabled={busy !== null || publicKey !== delivery.business}
                  onClick={() =>
                    run(
                      'fund',
                      () => buildFundXdr(publicKey!, delivery.id),
                      'Escrow funded.',
                    )
                  }
                />
              )}
              {delivery.status === 'Funded' && (
                <ActionButton
                  label="Mark picked up"
                  busy={busy === 'pickup'}
                  disabled={busy !== null || publicKey !== delivery.courier}
                  onClick={() => milestone('PickedUp', 'pickup')}
                />
              )}
              {delivery.status === 'PickedUp' && (
                <ActionButton
                  label="Mark in transit"
                  busy={busy === 'transit'}
                  disabled={busy !== null || publicKey !== delivery.courier}
                  onClick={() => milestone('InTransit', 'transit')}
                />
              )}
              {delivery.status === 'InTransit' && (
                <ActionButton
                  label="Report delivered"
                  busy={busy === 'deliver'}
                  disabled={busy !== null || publicKey !== delivery.courier}
                  onClick={() => milestone('Delivered', 'deliver')}
                />
              )}
              {delivery.status === 'DeliveredPendingConfirmation' && (
                <ActionButton
                  label="Confirm and release"
                  busy={busy === 'release'}
                  disabled={
                    busy !== null ||
                    (publicKey !== delivery.customer &&
                      publicKey !== delivery.verifier)
                  }
                  onClick={() =>
                    run(
                      'release',
                      () => buildReleaseXdr(publicKey!, delivery.id),
                      'Payment released.',
                    )
                  }
                />
              )}
              {['Created', 'Funded', 'PickedUp', 'InTransit'].includes(
                delivery.status,
              ) && (
                <ActionButton
                  label="Request refund"
                  busy={busy === 'refund'}
                  secondary
                  disabled={busy !== null || publicKey !== delivery.business}
                  onClick={() =>
                    run(
                      'refund',
                      () => buildRefundXdr(publicKey!, delivery.id),
                      'Delivery refunded.',
                    )
                  }
                />
              )}
            </div>
          </div>
        )}
      </section>

      {message && (
        <p className="break-all rounded-lg bg-emerald-50 p-4 text-sm text-emerald-800">
          {message}
        </p>
      )}
      {error && (
        <p className="rounded-lg bg-red-50 p-4 text-sm text-red-700">{error}</p>
      )}
    </div>
  );
}

function Field({
  label,
  value,
  onChange,
  type = 'text',
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  type?: string;
}) {
  return (
    <label>
      <span className="mb-1 block text-sm font-medium text-gray-700">{label}</span>
      <input
        type={type}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="w-full rounded-lg border border-gray-300 px-3 py-2 text-gray-950"
      />
    </label>
  );
}

function Detail({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg bg-gray-50 p-3">
      <dt className="text-gray-500">{label}</dt>
      <dd className="mt-1 font-medium text-gray-900">{value}</dd>
    </div>
  );
}

function ActionButton({
  label,
  busy,
  disabled,
  secondary = false,
  onClick,
}: {
  label: string;
  busy: boolean;
  disabled: boolean;
  secondary?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      className={
        secondary
          ? 'rounded-lg border border-gray-300 px-4 py-2 font-medium text-gray-700 hover:bg-gray-50 disabled:opacity-50'
          : 'rounded-lg bg-indigo-600 px-4 py-2 font-medium text-white hover:bg-indigo-700 disabled:opacity-50'
      }
    >
      {busy ? 'Confirming...' : label}
    </button>
  );
}
