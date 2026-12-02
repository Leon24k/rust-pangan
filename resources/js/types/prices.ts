export interface Region {
    id: number;
    province_id: number;
    province_name: string;
    name: string;
}

export interface Commodity {
    id: number;
    category_name: string;
    name: string;
    unit: string;
    sort: number;
}

/** A price compared with an earlier trading day; `pct` is a percentage such as 2.5. */
export interface Change {
    from: number;
    to: number;
    pct: number;
}

export interface WatchItem {
    id: number;
    region_id: number;
    commodity_id: number;
    market_type: number;
}

/** When to email about a watched commodity; `threshold_pct` arrives as decimal text such as `"15"`. */
export interface AlertRule {
    id: number;
    direction: 'up' | 'down';
    threshold_pct: string;
    window_days: 1 | 5 | 20;
    state: 'armed' | 'triggered';
}
