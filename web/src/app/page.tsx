'use client';

import { useCallback, useState } from 'react';
import AddTrustline from '@/components/AddTrustline';
import BalanceCard from '@/components/BalanceCard';
import ConnectWallet from '@/components/ConnectWallet';
import DeliveryEscrow from '@/components/DeliveryEscrow';
import FundAccount from '@/components/FundAccount';
import { useWallet } from '@/hooks/useWallet';

export default function Home() {
  const wallet = useWallet();
  const { publicKey, connecting } = wallet;
  const [refreshKey, setRefreshKey] = useState(0);
  const refresh = useCallback(() => setRefreshKey((key) => key + 1), []);

  return (
    <main className="min-h-screen w-full bg-slate-50">
      <div className="mx-auto max-w-4xl px-4 py-10">
        <header className="mb-8 flex items-start justify-between gap-4">
          <div>
            <p className="text-xs font-semibold uppercase tracking-widest text-indigo-600">
              Stellar testnet
            </p>
            <h1 className="text-3xl font-bold text-gray-950">
              Delivery Milestone Escrow
            </h1>
            <p className="mt-1 text-sm text-gray-500">
              Lock payment, verify delivery, and release funds on-chain.
            </p>
          </div>
          <ConnectWallet {...wallet} />
        </header>

        {!publicKey && !connecting && (
          <div className="rounded-xl border border-gray-200 bg-white py-14 text-center text-gray-500">
            <p>Connect Freighter to create or act on a delivery.</p>
            <p className="mt-2 text-sm">
              Contract reads remain available by entering a delivery ID below.
            </p>
          </div>
        )}

        {publicKey && (
          <section className="rounded-xl border border-gray-200 bg-white p-5 shadow-sm">
            <div className="flex flex-wrap items-center gap-3">
              <FundAccount publicKey={publicKey} onFunded={refresh} />
              <AddTrustline publicKey={publicKey} onDone={refresh} />
              <button
                onClick={refresh}
                className="text-sm text-gray-500 underline hover:text-gray-700"
              >
                Refresh balances
              </button>
            </div>
            <BalanceCard publicKey={publicKey} refreshKey={refreshKey} />
          </section>
        )}

        <DeliveryEscrow publicKey={publicKey} onBalanceChange={refresh} />

        <footer className="mt-10 text-center text-xs text-gray-400">
          Escrow custody and delivery transitions are enforced by Soroban.
        </footer>
      </div>
    </main>
  );
}
