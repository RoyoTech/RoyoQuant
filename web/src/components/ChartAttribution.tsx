const TRADINGVIEW_URL = 'https://www.tradingview.com/lightweight-charts/';

/**
 * Atribución exigida por la licencia de Lightweight Charts (Apache-2.0).
 * No eliminar: el enlace a TradingView debe permanecer visible junto al gráfico.
 */
export default function ChartAttribution({ note }: { note?: string }) {
  return (
    <div
      style={{
        display: 'flex',
        flexWrap: 'wrap',
        gap: 6,
        justifyContent: 'space-between',
        alignItems: 'baseline',
        marginTop: 8,
        fontSize: 11,
        color: 'var(--muted)',
      }}
    >
      <span>{note}</span>
      <span>
        Gráficos:{' '}
        <a
          href={TRADINGVIEW_URL}
          target="_blank"
          rel="noreferrer"
          style={{ color: 'var(--teal)' }}
        >
          Lightweight Charts™ de TradingView
        </a>{' '}
        · Apache-2.0
      </span>
    </div>
  );
}
