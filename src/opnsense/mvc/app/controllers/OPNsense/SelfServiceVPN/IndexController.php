<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\IndexController as BaseIndexController;

class IndexController extends BaseIndexController
{
    public function indexAction()
    {
        $this->view->title = gettext('Self-Service VPN');
        $this->view->generalForm = $this->getForm('general');
        $this->view->formDialogExitNode = $this->getForm('dialogExitNode');
        $this->view->formDialogUser = $this->getForm('dialogUser');
        $this->view->formDialogClient = $this->getForm('dialogClient');
        $this->view->formDialogMeshPeer = $this->getForm('dialogMeshPeer');
        $this->view->formDialogBackupServer = $this->getForm('dialogBackupServer');
        $this->view->pick('OPNsense/SelfServiceVPN/index');
    }
}
