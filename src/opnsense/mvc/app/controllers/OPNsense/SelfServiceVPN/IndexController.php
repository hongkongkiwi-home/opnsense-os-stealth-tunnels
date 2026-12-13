<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\IndexController as BaseIndexController;

class IndexController extends BaseIndexController
{
    public function indexAction()
    {
        $this->view->section = 'overview';
        $this->view->title = gettext('Self-Service VPN — Overview');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }

    public function clientsAction()
    {
        $this->view->section = 'clients';
        $this->view->title = gettext('Self-Service VPN — Clients & Users');
        $this->view->formDialogClient = $this->getForm('dialogClient');
        $this->view->formDialogUser = $this->getForm('dialogUser');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }

    public function routingAction()
    {
        $this->view->section = 'routing';
        $this->view->title = gettext('Self-Service VPN — Routing & Exits');
        $this->view->formDialogExitNode = $this->getForm('dialogExitNode');
        $this->view->formDialogMeshPeer = $this->getForm('dialogMeshPeer');
        $this->view->formDialogBackupServer = $this->getForm('dialogBackupServer');
        $this->view->formDialogRoutingList = $this->getForm('dialogRoutingList');
        $this->view->formDialogRoutingProfile = $this->getForm('dialogRoutingProfile');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }

    public function settingsAction()
    {
        $this->view->section = 'settings';
        $this->view->title = gettext('Self-Service VPN — Settings');
        $this->view->generalForm = $this->getForm('general');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }

    public function diagnosticsAction()
    {
        $this->view->section = 'diagnostics';
        $this->view->title = gettext('Self-Service VPN — Diagnostics & Logs');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }
}
