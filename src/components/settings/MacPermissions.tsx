import { CheckCircleFilled } from '@ant-design/icons';
import { useCallback, useEffect, useState } from 'react';
import { Alert, Button, Collapse, Space, Typography } from 'antd';
import { invoke } from '@tauri-apps/api/core';
import { relaunch } from '@tauri-apps/plugin-process';
import { useTranslation } from 'react-i18next';

interface PermissionStatus {
  required: boolean;
  accessibility: boolean;
  inputMonitoring: boolean;
  keyboardHook: boolean;
  capsLockUnavailable: boolean;
  ready: boolean;
  appPath: string;
}

export function MacPermissions() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<PermissionStatus | null>(null);
  const [error, setError] = useState('');
  const [pending, setPending] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setStatus(await invoke<PermissionStatus>('get_permission_status'));
      setError('');
    } catch (err) {
      setError(String(err));
    }
  }, []);

  useEffect(() => {
    let alive = true;
    const update = async () => {
      try {
        const next = await invoke<PermissionStatus>('get_permission_status');
        if (alive) { setStatus(next); setError(''); }
      } catch (err) {
        if (alive) setError(String(err));
      }
    };
    void update();
    const timer = window.setInterval(() => {
      if (!document.hidden) void update();
    }, 2000);
    window.addEventListener('focus', update);
    return () => {
      alive = false;
      window.clearInterval(timer);
      window.removeEventListener('focus', update);
    };
  }, []);

  const request = async (permission: string) => {
    setPending(permission);
    try {
      await invoke('open_permission_settings', { permission });
      await refresh();
    } catch (err) {
      setError(String(err));
    } finally {
      setPending(null);
    }
  };

  if (!status?.required) {
    return error ? <Alert type="error" message={t('permissions.checkFailed')} description={error} /> : null;
  }

  if (status.ready && !status.capsLockUnavailable) {
    return <div className="permissions-ready" role="status">
      <span className="permissions-summary"><CheckCircleFilled />{t('permissions.ready')}</span>
      {error && <Typography.Text type="danger">{error}</Typography.Text>}
    </div>;
  }

  const needsAccessibility = !status.accessibility;

  return (
    <Alert
      style={{ marginBottom: 20 }}
      showIcon
      type="warning"
      message={t(status.ready ? 'permissions.capsLockUnavailable'
        : needsAccessibility ? 'permissions.title' : 'permissions.keyboardUnavailable')}
      description={
        <Space direction="vertical" style={{ width: '100%' }}>
          <span>{t(status.ready ? 'permissions.capsLockRecovery'
            : needsAccessibility ? 'permissions.description' : 'permissions.keyboardRecovery')}</span>
          <Space wrap>
            {needsAccessibility ? (
              <Button type="primary" loading={pending === 'accessibility'} onClick={() => request('accessibility')}>
                {t('permissions.openAccessibility')}
              </Button>
            ) : (
              <>
                <Button type="primary" onClick={() => relaunch().catch(err => setError(String(err)))}>
                  {t('permissions.restart')}
                </Button>
                {!status.inputMonitoring && (
                  <Button loading={pending === 'inputMonitoring'} onClick={() => request('inputMonitoring')}>
                    {t('permissions.openInputMonitoring')}
                  </Button>
                )}
              </>
            )}
            <Button onClick={refresh}>{t('permissions.refresh')}</Button>
          </Space>
          <Collapse ghost size="small" items={[{
            key: 'recovery',
            label: t('permissions.troubleshooting'),
            children: <Space direction="vertical">
              <Typography.Text type="secondary">{t('permissions.recovery')}</Typography.Text>
              <Typography.Text style={{ overflowWrap: 'anywhere' }}>{status.appPath}</Typography.Text>
            </Space>,
          }]} />
          {error && <Typography.Text type="danger">{error}</Typography.Text>}
        </Space>
      }
    />
  );
}
