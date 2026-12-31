-- The session that runs now is not in the file: it belongs to this device until it ends.
-- An inner query gives plain text, so `json` marks it as JSON again.
SELECT json_object(
    'app', 'Midmari',
    'format', 1,
    'routines', json((
        SELECT json_group_array(json_object(
            'id', r.id, 'name', r.name, 'category', r.category, 'rounds', r.rounds,
            'prepare_seconds', r.prepare_seconds, 'skip_last_rest', json(iif(r.skip_last_rest, 'true', 'false')),
            'treadmill', json(iif(r.treadmill, 'true', 'false')), 'slack', json(iif(r.slack, 'true', 'false')), 'sound', r.sound, 'scene', r.scene,
            'steps', json((
                SELECT json_group_array(json_object(
                    'name', s.name, 'kind', s.kind, 'seconds', s.seconds, 'speed_kmh', s.speed, 'scene', s.scene,
                    'waits', json(iif(s.waits, 'true', 'false')), 'ends_routine', json(iif(s.ends_routine, 'true', 'false'))
                ) ORDER BY s.position) FROM steps s WHERE s.routine_id = r.id
            ))
        ) ORDER BY r.created_at, r.rowid) FROM routines r
    )),
    'scenes', json((
        SELECT json_group_array(json_object(
            'id', id, 'name', name, 'picture', picture, 'picture_light', picture_light, 'shows', shows, 'movement', movement,
            'sound', sound, 'volume', volume
        ) ORDER BY created_at, rowid) FROM scenes
    )),
    'sounds', json((
        SELECT json_group_array(json_object('id', id, 'name', name, 'file', file) ORDER BY created_at, rowid) FROM sounds
    )),
    'goals', json((
        SELECT json_group_array(json_object(
            'id', id, 'measure', measure, 'amount', amount, 'period', period, 'category', category,
            'weekdays', json(iif(weekdays, 'true', 'false'))
        ) ORDER BY created_at, rowid) FROM goals
    )),
    'planned_routines', json((
        SELECT json_group_array(json_object(
            'id', id, 'routine_id', routine_id, 'local_date', date(day * 86400, 'unixepoch'),
            'local_time', time(minute * 60, 'unixepoch'), 'rounds', rounds,
            'keeps_place', json(iif(keeps_place, 'true', 'false')), 'task_id', task_id, 'repeat_id', repeat_id
        ) ORDER BY day, minute) FROM planned_routines
    )),
    'repeats', json((
        SELECT json_group_array(json_object(
            'id', id, 'routine_id', routine_id, 'task_id', task_id, 'days', days,
            'local_time', time(minute * 60, 'unixepoch'), 'rounds', rounds, 'made_date', date(made_day * 86400, 'unixepoch')
        ) ORDER BY created_at, rowid) FROM repeats
    )),
    'tasks', json((
        SELECT json_group_array(json_object(
            'id', id, 'name', name, 'category', category, 'routine_id', routine_id, 'minutes', minutes,
            'due_date', date(due_day * 86400, 'unixepoch'), 'is_done', json(iif(is_done, 'true', 'false'))
        ) ORDER BY created_at, rowid) FROM tasks
    )),
    'meetings', json((
        SELECT json_group_array(json_object(
            'id', id, 'name', name, 'local_date', date(day * 86400, 'unixepoch'),
            'local_time', time(minute * 60, 'unixepoch'), 'minutes', minutes
        ) ORDER BY day, minute) FROM meetings
    )),
    'sessions', json((
        SELECT json_group_array(json_object(
            'id', x.id, 'routine_id', x.routine_id, 'routine', x.routine_name, 'category', x.category,
            'started_at', strftime('%Y-%m-%dT%H:%M:%SZ', x.started_at, 'unixepoch'),
            'local_date', date(x.day * 86400, 'unixepoch'), 'local_time', time(x.minute * 60, 'unixepoch'),
            'step', x.step, 'seconds_left', x.seconds_left, 'note', x.note, 'by_hand', json(iif(x.by_hand, 'true', 'false')), 'task_id', x.task_id, 'task', x.task_name,
            'steps', json((
                SELECT json_group_array(json_object(
                    'name', s.name, 'kind', s.kind, 'round', s.round, 'place', s.place, 'seconds', s.seconds,
                    'seconds_done', s.seconds_done, 'speed_kmh', s.speed, 'meters', s.meters, 'scene', s.scene,
                    'waits', json(iif(s.waits, 'true', 'false'))
                ) ORDER BY s.position) FROM session_steps s WHERE s.session_id = x.id
            ))
        ) ORDER BY x.started_at, x.rowid) FROM sessions x WHERE x.is_over
    ))
)
